//! Kunci rombongan dan penguncian paket.
//!
//! Semua HP dalam satu rombongan memegang rahasia yang sama dari kode QR. Paket dikunci di HP pengirim dan
//! dibuka di HP penerima, jadi penghubung di tengah tidak perlu bisa membacanya.

use chacha20poly1305::{ChaCha20Poly1305, Key, KeyInit, Nonce, aead::AeadInPlace};
use hkdf::Hkdf;
use sha2::Sha256;

pub const PANJANG_RAHASIA: usize = 16;
const TANDA: u8 = 0x4B;
/// Tanda (1), rombongan (8), sesi (8), nomor urut (4).
pub const PANJANG_KEPALA: usize = 21;
const PANJANG_SEGEL: usize = 16;

/// Bagian paket yang tidak dikunci. Cukup untuk meneruskan, tidak cukup untuk tahu isinya.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kepala {
    pub rombongan: [u8; 8],
    pub sesi: u64,
    pub urut: u32,
}

impl Kepala {
    pub fn baca(paket: &[u8]) -> Option<Self> {
        if paket.len() < PANJANG_KEPALA + PANJANG_SEGEL || paket[0] != TANDA {
            return None;
        }
        Some(Self {
            rombongan: paket[1..9].try_into().ok()?,
            sesi: u64::from_be_bytes(paket[9..17].try_into().ok()?),
            urut: u32::from_be_bytes(paket[17..21].try_into().ok()?),
        })
    }

    fn tulis(&self) -> [u8; PANJANG_KEPALA] {
        let mut k = [0; PANJANG_KEPALA];
        k[0] = TANDA;
        k[1..9].copy_from_slice(&self.rombongan);
        k[9..17].copy_from_slice(&self.sesi.to_be_bytes());
        k[17..21].copy_from_slice(&self.urut.to_be_bytes());
        k
    }

    /// Sesi diacak tiap perjalanan dan nomor urut selalu naik, jadi nonce tidak pernah berulang.
    fn nonce(&self) -> Nonce {
        let mut n = [0; 12];
        n[..8].copy_from_slice(&self.sesi.to_be_bytes());
        n[8..].copy_from_slice(&self.urut.to_be_bytes());
        n.into()
    }
}

#[derive(Clone)]
pub struct Kunci {
    pub rombongan: [u8; 8],
    sandi: ChaCha20Poly1305,
}

impl Kunci {
    pub fn dari_rahasia(rahasia: &[u8; PANJANG_RAHASIA]) -> Self {
        let hk = Hkdf::<Sha256>::new(Some(b"konvoiku v1"), rahasia);
        let (mut rombongan, mut kunci) = ([0; 8], [0; 32]);
        hk.expand(b"rombongan", &mut rombongan).expect("panjang sah");
        hk.expand(b"paket", &mut kunci).expect("panjang sah");
        Self { rombongan, sandi: ChaCha20Poly1305::new(Key::from_slice(&kunci)) }
    }

    pub fn kunci(&self, sesi: u64, urut: u32, isi: &[u8]) -> Vec<u8> {
        let kepala = Kepala { rombongan: self.rombongan, sesi, urut };
        let aad = kepala.tulis();
        let mut paket = Vec::with_capacity(PANJANG_KEPALA + isi.len() + PANJANG_SEGEL);
        paket.extend_from_slice(&aad);
        paket.extend_from_slice(isi);
        let segel = self
            .sandi
            .encrypt_in_place_detached(&kepala.nonce(), &aad, &mut paket[PANJANG_KEPALA..])
            .expect("isi paket kecil");
        paket.extend_from_slice(&segel);
        paket
    }

    /// `None` kalau paketnya bukan dari rombongan ini, atau isinya berubah di jalan.
    pub fn buka(&self, paket: &[u8]) -> Option<(Kepala, Vec<u8>)> {
        let kepala = Kepala::baca(paket)?;
        if kepala.rombongan != self.rombongan {
            return None;
        }
        let (badan, segel) = paket[PANJANG_KEPALA..].split_at(paket.len() - PANJANG_KEPALA - PANJANG_SEGEL);
        let mut isi = badan.to_vec();
        self.sandi.decrypt_in_place_detached(&kepala.nonce(), &paket[..PANJANG_KEPALA], &mut isi, segel.into()).ok()?;
        Some((kepala, isi))
    }
}

/// Membuang paket dobel, misalnya yang datang lewat dua jalur atau diputar ulang orang lain.
#[derive(Default)]
pub struct PenahanUlang {
    tertinggi: u32,
    pernah: bool,
    jendela: u128,
}

impl PenahanUlang {
    /// `true` kalau nomor ini baru pertama kali datang.
    pub fn baru(&mut self, urut: u32) -> bool {
        if !self.pernah {
            (self.pernah, self.tertinggi, self.jendela) = (true, urut, 1);
            return true;
        }
        if urut > self.tertinggi {
            let geser = urut - self.tertinggi;
            self.jendela = self.jendela.checked_shl(geser).unwrap_or(0) | 1;
            self.tertinggi = urut;
            return true;
        }
        let mundur = self.tertinggi - urut;
        if mundur >= 128 || self.jendela >> mundur & 1 == 1 {
            return false;
        }
        self.jendela |= 1 << mundur;
        true
    }
}

pub fn acak<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("sumber acak sistem");
    b
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn hanya_rombongan_yang_sama_bisa_membuka() {
        let a = Kunci::dari_rahasia(&[1; 16]);
        let b = Kunci::dari_rahasia(&[2; 16]);
        let paket = a.kunci(7, 9, b"halo");
        let (kepala, isi) = a.buka(&paket).unwrap();
        assert_eq!((kepala.sesi, kepala.urut, isi.as_slice()), (7, 9, b"halo".as_slice()));
        assert!(b.buka(&paket).is_none());
        // Satu bit berubah di mana pun, termasuk di kepala, membuat paketnya ditolak.
        for i in 0..paket.len() {
            let mut rusak = paket.clone();
            rusak[i] ^= 1;
            assert!(a.buka(&rusak).is_none(), "bita {i}");
        }
        assert!(a.buka(&[]).is_none());
        assert!(a.buka(&paket[..30]).is_none());
    }

    #[test]
    fn paket_dobel_dibuang() {
        let mut p = PenahanUlang::default();
        assert!(p.baru(5) && p.baru(7) && p.baru(6));
        assert!(!p.baru(5) && !p.baru(6) && !p.baru(7));
        assert!(p.baru(1000));
        assert!(!p.baru(7), "terlalu lama");
        assert!(p.baru(999) && !p.baru(999));
        assert!(p.baru(u32::MAX) && !p.baru(u32::MAX));
    }
}
