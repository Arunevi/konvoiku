//! Isi paket antar HP, sebelum dikunci.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Isi {
    /// Satu potongan suara 20 milidetik. `nomor` naik satu tiap potongan, jadi yang hilang kelihatan.
    Suara {
        nomor: u32,
        data: Vec<u8>,
    },
    /// Posisi terbaru, ditambah posisi lama yang belum sampai selama sambungan putus.
    Posisi(Vec<Ringkas>),
    Kabar(Kabar),
    /// Dijawab dengan `Pantul`, untuk mengukur waktu bolak-balik.
    Gema {
        t: u64,
    },
    Pantul {
        untuk: u64,
        t: u64,
    },
    Pamit,
}

/// Keadaan satu HP, dikirim tiap detik.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kabar {
    /// Tetap sama untuk satu HP, walau aplikasinya dibuka ulang di tengah jalan.
    pub anggota: u64,
    pub nama: String,
    /// 255 kalau tidak diketahui.
    pub baterai: u8,
    pub bisu: bool,
    pub pusat: bool,
    pub dengar: Vec<Dengar>,
}

/// Seberapa baik pengirim kabar ini menerima satu teman.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dengar {
    pub sesi: u64,
    pub hilang_persen: u8,
    /// Semua posisi sampai nomor ini sudah diterima.
    pub posisi_sampai: u16,
}

/// Posisi dalam 17 bita. Bentuk yang sama dipakai di semua jalur, termasuk LoRa nanti yang jatahnya kecil.
pub type Ringkas = [u8; 17];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Posisi {
    /// Naik satu tiap posisi, mulai dari 1. Cukup untuk 18 jam.
    pub nomor: u16,
    /// Jam GPS, supaya dua HP yang jamnya beda tetap bisa dicocokkan.
    pub waktu_ms: u64,
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub akurasi_m: u8,
    pub laju_kmh: u8,
    /// Searah jarum jam dari utara, 256 untuk satu putaran penuh.
    pub arah: u8,
}

impl Posisi {
    pub fn lat(&self) -> f64 {
        self.lat_e7 as f64 / 1e7
    }
    pub fn lon(&self) -> f64 {
        self.lon_e7 as f64 / 1e7
    }

    pub fn ringkas(&self) -> Ringkas {
        let mut b = [0; 17];
        b[..2].copy_from_slice(&self.nomor.to_be_bytes());
        // Cukup 32 bit terbawah, karena penerima tahu kira-kira sekarang jam berapa.
        b[2..6].copy_from_slice(&(self.waktu_ms as u32).to_be_bytes());
        b[6..10].copy_from_slice(&self.lat_e7.to_be_bytes());
        b[10..14].copy_from_slice(&self.lon_e7.to_be_bytes());
        [b[14], b[15], b[16]] = [self.akurasi_m, self.laju_kmh, self.arah];
        b
    }

    /// `sekitar` adalah jam penerima. Boleh meleset sampai tiga minggu.
    pub fn dari(b: &Ringkas, sekitar: u64) -> Self {
        let empat = |i: usize| [b[i], b[i + 1], b[i + 2], b[i + 3]];
        let beda = u32::from_be_bytes(empat(2)).wrapping_sub(sekitar as u32) as i32;
        Self {
            nomor: u16::from_be_bytes([b[0], b[1]]),
            waktu_ms: sekitar.saturating_add_signed(beda as i64),
            lat_e7: i32::from_be_bytes(empat(6)),
            lon_e7: i32::from_be_bytes(empat(10)),
            akurasi_m: b[14],
            laju_kmh: b[15],
            arah: b[16],
        }
    }
}

impl Isi {
    pub fn tulis(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("isi selalu bisa ditulis")
    }
    pub fn baca(b: &[u8]) -> Option<Self> {
        postcard::from_bytes(b).ok()
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn posisi_ringkas_bolak_balik() {
        let t = 1_800_000_000_123;
        let p = Posisi {
            nomor: 40_000,
            waktu_ms: t,
            lat_e7: -61_753_920,
            lon_e7: 1_068_271_530,
            akurasi_m: 6,
            laju_kmh: 61,
            arah: 200,
        };
        for meleset in [0i64, 90_000, -90_000, 86_400_000 * 20, -86_400_000 * 20] {
            assert_eq!(Posisi::dari(&p.ringkas(), t.saturating_add_signed(meleset)), p);
        }
        // Kepala, segel, dan isinya harus muat di jatah 100 bita jalur lambat.
        let isi = Isi::Posisi(vec![p.ringkas()]).tulis();
        assert!(crate::sandi::PANJANG_KEPALA + 16 + isi.len() <= 60);
    }

    #[test]
    fn isi_rusak_tidak_membuat_panik() {
        let asli = Isi::Kabar(Kabar {
            nama: "Budi".into(),
            dengar: vec![Dengar { sesi: 1, hilang_persen: 2, posisi_sampai: 3 }],
            ..Default::default()
        });
        let b = asli.tulis();
        assert_eq!(Isi::baca(&b), Some(asli));
        for i in 0..b.len() {
            let _ = Isi::baca(&b[..i]);
            let mut r = b.clone();
            r[i] = 0xff;
            let _ = Isi::baca(&r);
        }
    }
}
