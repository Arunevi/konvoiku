//! Suara: Opus 20 milidetik, dan penyangga yang meratakan paket yang datangnya tidak teratur.

use opusic_sys as opus;
use std::collections::BTreeMap;

pub const LAJU: i32 = 16_000;
/// 20 milidetik.
pub const SAMPEL: usize = 320;
const BITRATE: i32 = 24_000;

pub type Potongan = [i16; SAMPEL];

pub struct Pengode(*mut opus::OpusEncoder);
unsafe impl Send for Pengode {}

impl Pengode {
    pub fn baru() -> Self {
        let mut salah = 0;
        // SAFETY: ukuran dan laju sah, dan penunjuknya dicek sebelum dipakai.
        unsafe {
            let e = opus::opus_encoder_create(LAJU, 1, opus::OPUS_APPLICATION_VOIP, &mut salah);
            assert!(!e.is_null() && salah == 0, "opus: {salah}");
            for (minta, nilai) in [
                (opus::OPUS_SET_BITRATE_REQUEST, BITRATE),
                // Ukuran paket tetap, jadi catatan paket hilang tidak tergantung sedang bicara atau diam.
                (opus::OPUS_SET_VBR_REQUEST, 0),
                (opus::OPUS_SET_COMPLEXITY_REQUEST, 5),
                (opus::OPUS_SET_SIGNAL_REQUEST, opus::OPUS_SIGNAL_VOICE),
                // Tiap paket membawa salinan kasar paket sebelumnya, untuk menambal yang hilang satu-satu.
                (opus::OPUS_SET_INBAND_FEC_REQUEST, 1),
                (opus::OPUS_SET_PACKET_LOSS_PERC_REQUEST, 15),
            ] {
                let r = opus::opus_encoder_ctl(e, minta, nilai);
                assert_eq!(r, 0, "opus ctl {minta}");
            }
            Self(e)
        }
    }

    pub fn kode(&mut self, pcm: &Potongan) -> Vec<u8> {
        let mut b = vec![0u8; 400];
        // SAFETY: panjang kedua larik sama dengan yang disebutkan.
        let n = unsafe { opus::opus_encode(self.0, pcm.as_ptr(), SAMPEL as i32, b.as_mut_ptr(), b.len() as i32) };
        b.truncate(n.max(0) as usize);
        b
    }
}

impl Drop for Pengode {
    fn drop(&mut self) {
        // SAFETY: penunjuk dari opus_encoder_create, dibuang sekali.
        unsafe { opus::opus_encoder_destroy(self.0) }
    }
}

struct Pembuka(*mut opus::OpusDecoder);
unsafe impl Send for Pembuka {}

impl Pembuka {
    fn baru() -> Self {
        let mut salah = 0;
        // SAFETY: seperti Pengode::baru.
        let d = unsafe { opus::opus_decoder_create(LAJU, 1, &mut salah) };
        assert!(!d.is_null() && salah == 0, "opus: {salah}");
        Self(d)
    }

    /// `data` kosong berarti menambal dari suara sebelumnya. `cadangan` memakai salinan di paket berikutnya.
    fn buka(&mut self, data: Option<&[u8]>, cadangan: bool, pcm: &mut Potongan) {
        let (p, n) = data.map_or((std::ptr::null(), 0), |d| (d.as_ptr(), d.len() as i32));
        // SAFETY: panjang larik sesuai, dan opus menerima penunjuk kosong dengan panjang 0.
        let r = unsafe { opus::opus_decode(self.0, p, n, pcm.as_mut_ptr(), SAMPEL as i32, cadangan as i32) };
        if r != SAMPEL as i32 {
            pcm.fill(0);
        }
    }
}

impl Drop for Pembuka {
    fn drop(&mut self) {
        // SAFETY: penunjuk dari opus_decoder_create, dibuang sekali.
        unsafe { opus::opus_decoder_destroy(self.0) }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct HitunganSuara {
    /// Potongan yang terdengar utuh.
    pub utuh: u32,
    /// Potongan yang ditambal, jadi terdengar sedikit cacat.
    pub tambal: u32,
    /// Paket yang sampai, tapi sesudah gilirannya diputar.
    pub telat: u32,
}

const AWAL: usize = 3;
const PALING_DALAM: usize = 25;
const TAMBAL_MAKSIMAL: u32 = 8;
const JENDELA: u32 = 100;

/// Menahan suara satu teman sebentar sebelum diputar.
///
/// Kedalamannya mengatur diri sendiri: bertambah saat kehabisan, berkurang kalau selama 2 detik selalu berlebih.
pub struct Penyangga {
    pembuka: Pembuka,
    potongan: BTreeMap<u32, Vec<u8>>,
    /// Nomor yang diputar berikutnya. `None` selama menunggu cukup isi.
    giliran: Option<u32>,
    /// Nomor di bawah ini sudah lewat.
    batas: u32,
    kosong: u32,
    menunggu: u32,
    paling_dangkal: usize,
    dihitung: u32,
    pub hitungan: HitunganSuara,
}

impl Default for Penyangga {
    fn default() -> Self {
        Self {
            pembuka: Pembuka::baru(),
            potongan: BTreeMap::new(),
            giliran: None,
            batas: 0,
            kosong: 0,
            menunggu: 0,
            paling_dangkal: usize::MAX,
            dihitung: 0,
            hitungan: HitunganSuara::default(),
        }
    }
}

impl Penyangga {
    pub fn masuk(&mut self, nomor: u32, data: Vec<u8>) {
        if nomor < self.batas {
            self.hitungan.telat += 1;
            return;
        }
        self.potongan.insert(nomor, data);
        while self.potongan.len() > PALING_DALAM {
            self.potongan.pop_first();
            if let Some(&n) = self.potongan.keys().next() {
                self.batas = n;
                self.giliran = self.giliran.map(|g| g.max(n));
            }
        }
    }

    pub fn kedalaman_ms(&self) -> u32 {
        self.potongan.len() as u32 * 20
    }

    /// Mengisi 20 milidetik berikutnya. `false` kalau tidak ada suara.
    pub fn ambil(&mut self, pcm: &mut Potongan) -> bool {
        let giliran = match self.giliran {
            Some(g) => g,
            None => {
                let Some(&pertama) = self.potongan.keys().next() else { return false };
                self.menunggu += 1;
                if self.potongan.len() < AWAL && self.menunggu < 2 * AWAL as u32 {
                    return false;
                }
                (self.menunggu, self.kosong, self.dihitung, self.paling_dangkal) = (0, 0, 0, usize::MAX);
                pertama
            }
        };
        if let Some(d) = self.potongan.remove(&giliran) {
            self.pembuka.buka(Some(&d), false, pcm);
            self.hitungan.utuh += 1;
            self.kosong = 0;
            self.maju(giliran + 1);
            self.rampingkan();
            return true;
        }
        self.hitungan.tambal += 1;
        if self.potongan.is_empty() {
            // Belum tentu hilang, mungkin hanya terlambat. Gilirannya ditahan, jadi penyangganya jadi lebih dalam.
            self.kosong += 1;
            if self.kosong > TAMBAL_MAKSIMAL {
                self.giliran = None;
                self.hitungan.tambal -= 1;
                return false;
            }
            self.pembuka.buka(None, false, pcm);
            let redup = 256 - 32 * (self.kosong as i32 - 1);
            pcm.iter_mut().for_each(|s| *s = (*s as i32 * redup / 256) as i16);
            self.giliran = Some(giliran);
            return true;
        }
        let pertama = *self.potongan.keys().next().unwrap();
        if pertama - giliran > TAMBAL_MAKSIMAL {
            // Putus lama. Langsung lanjut dari yang terbaru.
            self.maju(pertama);
            self.pembuka.buka(None, false, pcm);
        } else {
            let berikut = self.potongan.get(&(giliran + 1)).map(Vec::as_slice);
            self.pembuka.buka(berikut, berikut.is_some(), pcm);
            self.maju(giliran + 1);
        }
        true
    }

    fn maju(&mut self, ke: u32) {
        self.giliran = Some(ke);
        self.batas = ke;
    }

    fn rampingkan(&mut self) {
        self.paling_dangkal = self.paling_dangkal.min(self.potongan.len());
        self.dihitung += 1;
        if self.dihitung < JENDELA {
            return;
        }
        // Satu potongan dibuang tiap 2 detik paling banyak, jadi hampir tidak terdengar.
        if self.paling_dangkal >= 2
            && let Some((n, d)) = self.potongan.pop_first()
        {
            self.pembuka.buka(Some(&d), false, &mut [0; SAMPEL]);
            self.maju(n + 1);
        }
        (self.dihitung, self.paling_dangkal) = (0, usize::MAX);
    }
}

/// Keras suara 0 sampai 100, untuk tanda "sedang bicara" di layar.
pub fn keras(pcm: &[i16]) -> u8 {
    let rata = pcm.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / pcm.len().max(1) as f64;
    let db = 10.0 * (rata / (32768.0f64 * 32768.0)).max(1e-10).log10();
    ((db + 60.0) / 50.0 * 100.0).clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod uji {
    use super::*;

    /// Mirip huruf hidup: nada dasar sekitar 130 Hz dengan banyak nada ikutan, keras-lemah seperti orang bicara.
    fn nada(i: usize) -> Potongan {
        std::array::from_fn(|k| {
            let t = (i * SAMPEL + k) as f64 / LAJU as f64;
            let fase = std::f64::consts::TAU * (130.0 * t - 4.0 * (t * 2.0).cos());
            let gelombang: f64 = (1..20).map(|h| (fase * h as f64).sin() / h as f64).sum();
            (gelombang * 5000.0 * (0.7 + 0.3 * (t * 8.0).sin())) as i16
        })
    }

    fn paket(n: usize) -> Vec<Vec<u8>> {
        let mut p = Pengode::baru();
        (0..n).map(|i| p.kode(&nada(i))).collect()
    }

    #[test]
    fn ukuran_paket_tetap() {
        let mut p = Pengode::baru();
        let bicara = p.kode(&nada(3)).len();
        assert_eq!(bicara, 60);
        for _ in 0..20 {
            assert_eq!(p.kode(&[0; SAMPEL]).len(), bicara);
        }
    }

    #[test]
    fn jalur_lancar_utuh_dan_jedanya_kecil() {
        let mut b = Penyangga::default();
        let mut pcm = [0; SAMPEL];
        let mut keluar = 0;
        for (i, d) in paket(500).into_iter().enumerate() {
            b.masuk(i as u32, d);
            keluar += b.ambil(&mut pcm) as u32;
        }
        assert!(keluar >= 497);
        assert_eq!((b.hitungan.tambal, b.hitungan.telat), (0, 0));
        assert!(b.kedalaman_ms() <= 60, "{}", b.kedalaman_ms());
        assert!(keras(&pcm) > 50);
    }

    #[test]
    fn satu_satu_hilang_ditambal_tanpa_menambah_jeda() {
        let mut b = Penyangga::default();
        let mut pcm = [0; SAMPEL];
        for (i, d) in paket(500).into_iter().enumerate() {
            if i % 10 != 5 {
                b.masuk(i as u32, d);
            }
            if b.ambil(&mut pcm) {
                assert!(keras(&pcm) > 20, "suara hilang di {i}");
            }
        }
        assert_eq!(b.hitungan.tambal, 50);
        assert!(b.kedalaman_ms() <= 60);
    }

    #[test]
    fn datang_bergerombol_membuat_penyangga_lebih_dalam_lalu_surut_lagi() {
        let mut b = Penyangga::default();
        let mut pcm = [0; SAMPEL];
        let p = paket(1400);
        // WiFi yang sedang hemat daya menahan paket, lalu melepasnya tiap 100 milidetik.
        for (i, lima) in p[..600].chunks(5).enumerate() {
            for (k, d) in lima.iter().enumerate() {
                b.masuk((i * 5 + k) as u32, d.clone());
            }
            (0..5).for_each(|_| {
                b.ambil(&mut pcm);
            });
        }
        let t = b.hitungan.tambal;
        assert!(t < 12, "tambal {t}");
        let dalam = b.kedalaman_ms();
        for (i, d) in p.into_iter().enumerate().skip(600) {
            b.masuk(i as u32, d);
            b.ambil(&mut pcm);
        }
        assert_eq!(b.hitungan.tambal, t, "tidak boleh ada tambalan baru setelah lancar");
        assert!(b.kedalaman_ms() <= 60, "dari {dalam} ke {}", b.kedalaman_ms());
    }

    #[test]
    fn putus_lama_lalu_lanjut_tanpa_memutar_suara_basi() {
        let mut b = Penyangga::default();
        let mut pcm = [0; SAMPEL];
        let p = paket(900);
        for i in 0..100 {
            b.masuk(i, p[i as usize].clone());
            b.ambil(&mut pcm);
        }
        let bunyi = (0..500).filter(|_| b.ambil(&mut pcm)).count();
        assert!(bunyi <= 12, "harus diam setelah putus, bukan {bunyi}");
        for i in 600..700 {
            b.masuk(i, p[i as usize].clone());
            b.ambil(&mut pcm);
        }
        b.masuk(50, p[50].clone());
        assert_eq!(b.hitungan.telat, 1);
        assert!(b.kedalaman_ms() <= 80, "{}", b.kedalaman_ms());
    }

    #[test]
    fn paket_acak_tidak_membuat_panik() {
        let mut b = Penyangga::default();
        let mut pcm = [0; SAMPEL];
        for i in 0..300u32 {
            let acak: [u8; 90] = crate::sandi::acak();
            b.masuk(i, acak[..(i % 90) as usize].to_vec());
            b.ambil(&mut pcm);
        }
    }
}
