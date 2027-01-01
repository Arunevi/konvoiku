//! Jarak, arah, dan jejak posisi.

use crate::paket::Posisi;

const JARI_BUMI: f64 = 6_371_008.8;

pub fn jarak_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let (dl, dn) = ((lb - la) / 2.0, (b.1 - a.1).to_radians() / 2.0);
    let h = dl.sin().powi(2) + la.cos() * lb.cos() * dn.sin().powi(2);
    2.0 * JARI_BUMI * h.sqrt().min(1.0).asin()
}

/// Arah dari `a` ke `b`, derajat dari utara searah jarum jam.
pub fn arah_derajat(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb, dn) = (a.0.to_radians(), b.0.to_radians(), (b.1 - a.1).to_radians());
    let y = dn.sin() * lb.cos();
    let x = la.cos() * lb.sin() - la.sin() * lb.cos() * dn.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

/// Posisi satu HP dari waktu ke waktu, berurutan menurut jam GPS.
#[derive(Default)]
pub struct Jejak(Vec<(u64, f64, f64)>);

impl Jejak {
    pub fn tambah(&mut self, waktu_ms: u64, lat: f64, lon: f64) {
        // Posisi susulan datang terlambat, jadi dicari tempatnya dari belakang.
        let i = self.0.iter().rposition(|p| p.0 <= waktu_ms).map_or(0, |i| i + 1);
        if i > 0 && self.0[i - 1].0 == waktu_ms {
            return;
        }
        self.0.insert(i, (waktu_ms, lat, lon));
    }

    /// Posisi pada satu saat. `None` kalau GPS-nya kosong di sekitar saat itu, supaya jaraknya tidak dikarang.
    pub fn pada(&self, waktu_ms: u64) -> Option<(f64, f64)> {
        const CELAH: u64 = 5_000;
        const UJUNG: u64 = 1_500;
        let i = self.0.partition_point(|p| p.0 <= waktu_ms);
        let (kiri, kanan) = (i.checked_sub(1).map(|i| self.0[i]), self.0.get(i).copied());
        match (kiri, kanan) {
            (Some(a), Some(b)) if b.0 - a.0 <= CELAH => {
                let f = (waktu_ms - a.0) as f64 / (b.0 - a.0) as f64;
                Some((a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f))
            }
            (Some(a), _) if waktu_ms - a.0 <= UJUNG => Some((a.1, a.2)),
            (_, Some(b)) if b.0 - waktu_ms <= UJUNG => Some((b.1, b.2)),
            _ => None,
        }
    }
}

/// Posisi yang sudah dikirim tapi belum tentu sampai.
#[derive(Default)]
pub struct Riwayat {
    semua: Vec<Posisi>,
}

pub const PER_PAKET: usize = 20;

impl Riwayat {
    /// Nomor mulai dari 1, jadi 0 berarti belum ada yang sampai.
    pub fn tambah(&mut self, mut p: Posisi) {
        if self.semua.len() >= u16::MAX as usize {
            return;
        }
        p.nomor = self.semua.len() as u16 + 1;
        self.semua.push(p);
    }

    pub fn terbaru(&self) -> Option<Posisi> {
        self.semua.last().copied()
    }

    /// Posisi lama setelah nomor `sampai`, tanpa yang terbaru karena itu selalu ikut dikirim sendiri.
    pub fn susulan(&self, sampai: u16, paling_banyak: usize) -> &[Posisi] {
        let akhir = self.semua.len().saturating_sub(1);
        let awal = (sampai as usize).min(akhir);
        &self.semua[awal..akhir.min(awal + paling_banyak)]
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn jarak_dan_arah() {
        let monas = (-6.175392, 106.827153);
        let utara = (monas.0 + 0.001, monas.1);
        let timur = (monas.0, monas.1 + 0.001);
        assert!((jarak_m(monas, utara) - 111.19).abs() < 0.1);
        assert!((jarak_m(monas, timur) - 110.55).abs() < 0.1);
        assert!(arah_derajat(monas, utara) < 0.01);
        assert!((arah_derajat(monas, timur) - 90.0).abs() < 0.01);
        assert!((arah_derajat(timur, monas) - 270.0).abs() < 0.01);
        assert_eq!(jarak_m(monas, monas), 0.0);
    }

    #[test]
    fn jejak_menengahi_dan_tidak_mengarang() {
        let mut j = Jejak::default();
        j.tambah(10_000, 1.0, 1.0);
        j.tambah(30_000, 3.0, 3.0);
        j.tambah(12_000, 2.0, 2.0); // susulan
        j.tambah(12_000, 9.0, 9.0); // dobel
        assert_eq!(j.pada(11_000), Some((1.5, 1.5)));
        assert_eq!(j.pada(13_000), Some((2.0, 2.0)));
        assert_eq!(j.pada(20_000), None);
        assert_eq!(j.pada(29_000), Some((3.0, 3.0)));
        assert_eq!(j.pada(40_000), None);
        assert_eq!(Jejak::default().pada(5), None);
    }

    #[test]
    fn susulan_mengisi_yang_hilang() {
        let mut r = Riwayat::default();
        assert!(r.susulan(0, 20).is_empty());
        for _ in 0..50 {
            r.tambah(Posisi::default());
        }
        assert_eq!(r.terbaru().unwrap().nomor, 50);
        assert!(r.susulan(50, 20).is_empty() && r.susulan(49, 20).is_empty() && r.susulan(99, 20).is_empty());
        let s: Vec<u16> = r.susulan(10, 20).iter().map(|p| p.nomor).collect();
        assert_eq!((s[0], s.len(), s[19]), (11, 20, 30));
        assert_eq!(r.susulan(40, 20).last().unwrap().nomor, 49);
    }
}
