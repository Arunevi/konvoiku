//! Catatan ukur: jarak dibanding paket hilang dan jeda.
//!
//! Selama perjalanan, tiap detik ditulis ke berkas di HP, jadi catatannya selamat walau aplikasinya dimatikan
//! sistem. Hasil selalu dihitung dari berkas itu. Berkasnya berisi posisi dan tidak pernah dibagikan. Yang
//! dibagikan hanya ringkasan dan tabel per detik, yang isinya jarak saja.

use crate::lokasi::{Jejak, jarak_m};
use crate::paket::Posisi;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Display, Write as _};
use std::fs::File;
use std::io::{self, BufWriter, Write as _};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Detik {
    pub harap: u32,
    pub terima: u32,
    pub rtt_ms: Option<u32>,
    pub penyangga_ms: u32,
    pub tambal: u32,
}

pub struct Catatan(BufWriter<File>);

fn bersih(s: &str) -> String {
    s.chars().map(|c| if c == '|' || c.is_control() { ' ' } else { c }).collect()
}

fn atau<T: Display>(v: Option<T>) -> String {
    v.map_or("-".into(), |v| v.to_string())
}

impl Catatan {
    pub fn buat(jalan: &str, mulai_ms: u64, nama: &str, keterangan: &str) -> io::Result<Self> {
        let mut c = Self(BufWriter::new(File::create(jalan)?));
        c.baris(format_args!("K|1|{mulai_ms}|{}|{}", bersih(nama), bersih(keterangan)));
        c.simpan();
        Ok(c)
    }

    fn baris(&mut self, isi: std::fmt::Arguments) {
        // Penyimpanan penuh tidak boleh menghentikan obrolan.
        let _ = self.0.write_fmt(isi);
        let _ = self.0.write_all(b"\n");
    }

    pub fn simpan(&mut self) {
        let _ = self.0.flush();
    }

    pub fn teman(&mut self, sesi: u64, anggota: u64, nama: &str) {
        self.baris(format_args!("T|{sesi}|{anggota}|{}", bersih(nama)));
    }

    pub fn posisi_sendiri(&mut self, p: &Posisi) {
        self.baris(format_args!("S|{}|{:.7}|{:.7}|{}", p.waktu_ms, p.lat(), p.lon(), p.akurasi_m));
    }

    pub fn posisi_teman(&mut self, sesi: u64, p: &Posisi) {
        self.baris(format_args!("P|{sesi}|{}|{:.7}|{:.7}|{}", p.waktu_ms, p.lat(), p.lon(), p.akurasi_m));
    }

    pub fn detik(&mut self, sesi: u64, waktu: u64, d: &Detik) {
        let Detik { harap, terima, rtt_ms, penyangga_ms, tambal } = d;
        self.baris(format_args!("D|{sesi}|{waktu}|{harap}|{terima}|{}|{penyangga_ms}|{tambal}", atau(*rtt_ms)));
    }

    pub fn denyut(&mut self, waktu: u64, layar: bool, baterai: u8, rssi: Option<i32>, seluler: Option<bool>) {
        let seluler = atau(seluler.map(u8::from));
        self.baris(format_args!("H|{waktu}|{}|{baterai}|{}|{seluler}", layar as u8, atau(rssi)));
    }

    pub fn kejadian(&mut self, waktu: u64, teks: &str) {
        self.baris(format_args!("C|{waktu}|{}", bersih(teks)));
    }

    pub fn selesai(&mut self, waktu: u64) {
        self.baris(format_args!("Z|{waktu}"));
        self.simpan();
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Hasil {
    pub mulai_ms: u64,
    pub lama_detik: u32,
    /// `false` kalau aplikasinya berhenti tanpa ditutup, misalnya dimatikan sistem.
    pub selesai_wajar: bool,
    pub nama: String,
    pub keterangan: String,
    pub layar_mati_detik: u32,
    /// Berapa kali dan berapa lama aplikasinya tidak jalan di tengah perjalanan.
    pub beku_kali: u32,
    pub beku_detik: u32,
    pub kejadian: Vec<String>,
    pub teman: Vec<HasilTeman>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct HasilTeman {
    pub nama: String,
    pub detik: u32,
    pub hilang_persen: f64,
    /// Ujung jarak terjauh yang suaranya masih bagus, dihitung dari yang paling dekat.
    pub jarak_bagus_m: Option<u32>,
    pub jarak_terjauh_m: Option<u32>,
    /// Detik yang jaraknya tidak diketahui karena GPS kosong.
    pub tanpa_jarak_detik: u32,
    pub putus_detik: u32,
    /// Bagian dari `putus_detik` yang HP ini masih dapat sinyal seluler, jadi bisa ditolong jalur internet.
    pub putus_bersinyal_detik: u32,
    pub putus: Vec<Putus>,
    pub baris: Vec<Baris>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Putus {
    /// Detik sejak perjalanan mulai.
    pub mulai_detik: u32,
    pub lama_detik: u32,
    pub jarak_putus_m: Option<u32>,
    /// Kosong kalau tidak pernah tersambung lagi.
    pub jarak_sambung_m: Option<u32>,
    pub tersambung_lagi: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Baris {
    pub dari_m: u32,
    pub sampai_m: Option<u32>,
    pub detik: u32,
    /// Hanya dari detik yang tersambung.
    pub hilang_persen: f64,
    pub putus_detik: u32,
    pub rtt_ms: Option<u32>,
    pub rtt_buruk_ms: Option<u32>,
    pub rssi: Option<i32>,
    pub bagus: bool,
}

const BATAS_JARAK: [u32; 9] = [0, 10, 25, 50, 75, 100, 150, 200, 300];
/// Di bawah ini datanya terlalu sedikit untuk disimpulkan.
const CUKUP_DETIK: u32 = 10;
const PUTUS_MINIMAL: u32 = 3;

struct Titik {
    waktu: u64,
    d: Detik,
    jarak: Option<f64>,
    layar: bool,
    rssi: Option<i32>,
    seluler: bool,
}

struct Denyut {
    waktu: u64,
    layar: bool,
    rssi: Option<i32>,
    seluler: bool,
}

struct Bacaan {
    mulai: u64,
    akhir: u64,
    nama: String,
    keterangan: String,
    wajar: bool,
    denyut: Vec<Denyut>,
    kejadian: Vec<(u64, String)>,
    teman: Vec<(String, Vec<Titik>)>,
}

fn baca(jalan: &str) -> Option<Bacaan> {
    // Baris terakhir bisa terpotong kalau aplikasinya dimatikan, jadi baris yang rusak dilewati saja.
    let isi = String::from_utf8_lossy(&std::fs::read(jalan).ok()?).into_owned();
    let mut b = Bacaan {
        mulai: 0,
        akhir: 0,
        nama: String::new(),
        keterangan: String::new(),
        wajar: false,
        denyut: vec![],
        kejadian: vec![],
        teman: vec![],
    };
    let mut aku = Jejak::default();
    let mut siapa: HashMap<u64, u64> = HashMap::new();
    let mut nama: BTreeMap<u64, String> = BTreeMap::new();
    let mut jejak: HashMap<u64, Jejak> = HashMap::new();
    let mut detik: Vec<(u64, u64, Detik)> = vec![];
    for l in isi.lines() {
        let k: Vec<&str> = l.split('|').collect();
        let n = |i: usize| k.get(i).and_then(|v| v.parse::<u64>().ok());
        let f = |i: usize| k.get(i).and_then(|v| v.parse::<f64>().ok());
        let _ = (|| {
            match k[0] {
                "K" => {
                    b.mulai = n(2)?;
                    b.akhir = b.mulai;
                    b.nama = k.get(3)?.to_string();
                    b.keterangan = k.get(4)?.to_string();
                }
                "T" => {
                    siapa.insert(n(1)?, n(2)?);
                    nama.insert(n(2)?, k.get(3)?.to_string());
                }
                "S" => aku.tambah(n(1)?, f(2)?, f(3)?),
                "P" => jejak.entry(*siapa.get(&n(1)?)?).or_default().tambah(n(2)?, f(3)?, f(4)?),
                "D" => {
                    let d = Detik {
                        harap: n(3)? as u32,
                        terima: n(4)? as u32,
                        rtt_ms: n(5).map(|v| v as u32),
                        penyangga_ms: n(6)? as u32,
                        tambal: n(7)? as u32,
                    };
                    detik.push((*siapa.get(&n(1)?)?, n(2)?, d));
                }
                "H" => b.denyut.push(Denyut {
                    waktu: n(1)?,
                    layar: *k.get(2)? == "1",
                    rssi: k.get(4)?.parse().ok(),
                    seluler: k.get(5) == Some(&"1"),
                }),
                "C" => b.kejadian.push((n(1)?, k.get(2)?.to_string())),
                "Z" => b.wajar = true,
                _ => {}
            }
            Some(())
        })();
    }
    if b.mulai == 0 {
        return None;
    }
    b.akhir = b.denyut.last().map_or(b.mulai, |h| h.waktu);
    for (anggota, nama) in nama {
        let titik = detik
            .iter()
            .filter(|(a, ..)| *a == anggota)
            .map(|&(_, waktu, d)| {
                let i = b.denyut.partition_point(|h| h.waktu <= waktu).saturating_sub(1);
                let h = b.denyut.get(i);
                let jarak =
                    aku.pada(waktu).zip(jejak.get(&anggota).and_then(|j| j.pada(waktu))).map(|(a, t)| jarak_m(a, t));
                Titik {
                    waktu,
                    d,
                    jarak,
                    layar: h.is_none_or(|h| h.layar),
                    rssi: h.and_then(|h| h.rssi),
                    seluler: h.is_some_and(|h| h.seluler),
                }
            })
            .collect();
        b.teman.push((nama, titik));
    }
    Some(b)
}

fn persen(hilang: u64, harap: u64) -> f64 {
    if harap == 0 { 0.0 } else { hilang as f64 * 100.0 / harap as f64 }
}

fn urutan<T: Ord + Copy>(v: &mut [T], bagian: f64) -> Option<T> {
    v.sort_unstable();
    v.get(((v.len() as f64 * bagian) as usize).min(v.len().saturating_sub(1))).copied()
}

fn hitung_baris(titik: &[Titik], dari: u32, sampai: Option<u32>) -> Option<Baris> {
    let isi: Vec<&Titik> = titik
        .iter()
        .filter(|t| t.jarak.is_some_and(|j| j >= dari as f64 && sampai.is_none_or(|s| j < s as f64)))
        .collect();
    if isi.is_empty() {
        return None;
    }
    let sambung: Vec<&&Titik> = isi.iter().filter(|t| t.d.terima > 0).collect();
    let harap: u64 = sambung.iter().map(|t| t.d.harap as u64).sum();
    let terima: u64 = sambung.iter().map(|t| t.d.terima.min(t.d.harap) as u64).sum();
    let mut rtt: Vec<u32> = sambung.iter().filter_map(|t| t.d.rtt_ms).collect();
    let mut rssi: Vec<i32> = sambung.iter().filter_map(|t| t.rssi).collect();
    let detik = isi.len() as u32;
    let putus_detik = detik - sambung.len() as u32;
    let hilang_persen = persen(harap - terima, harap);
    Some(Baris {
        dari_m: dari,
        sampai_m: sampai,
        detik,
        hilang_persen,
        putus_detik,
        rtt_ms: urutan(&mut rtt, 0.5),
        rtt_buruk_ms: urutan(&mut rtt, 0.95),
        rssi: urutan(&mut rssi, 0.5),
        bagus: hilang_persen < 5.0 && putus_detik * 10 <= detik,
    })
}

fn hitung_putus(titik: &[Titik], mulai: u64) -> Vec<Putus> {
    let meter = |t: &Titik| t.jarak.map(|j| j.round() as u32);
    let mut semua = vec![];
    let mut i = 0;
    while i < titik.len() {
        let j = i + titik[i..].iter().take_while(|t| t.d.terima == 0).count();
        if j - i >= PUTUS_MINIMAL as usize {
            semua.push(Putus {
                mulai_detik: (titik[i].waktu.saturating_sub(mulai) / 1000) as u32,
                lama_detik: (j - i) as u32,
                jarak_putus_m: meter(&titik[i]),
                jarak_sambung_m: titik.get(j).and_then(meter),
                tersambung_lagi: j < titik.len(),
            });
        }
        i = j + 1;
    }
    semua
}

/// Menghitung hasil dari catatan satu perjalanan. `None` kalau berkasnya tidak ada atau bukan catatan Konvoiku.
#[uniffi::export]
pub fn baca_hasil(jalan: String) -> Option<Hasil> {
    let b = baca(&jalan)?;
    let sela: Vec<u64> =
        b.denyut.windows(2).map(|w| w[1].waktu.saturating_sub(w[0].waktu)).filter(|s| *s > 3_500).collect();
    let teman = b
        .teman
        .iter()
        .filter(|(_, t)| !t.is_empty())
        .map(|(nama, titik)| {
            let baris: Vec<Baris> = BATAS_JARAK
                .iter()
                .enumerate()
                .filter_map(|(i, &d)| hitung_baris(titik, d, BATAS_JARAK.get(i + 1).copied()))
                .collect();
            let terjauh = titik
                .iter()
                .filter(|t| t.d.terima > 0)
                .filter_map(|t| t.jarak)
                .fold(None, |m: Option<f64>, j| Some(m.map_or(j, |m| m.max(j))));
            let jarak_bagus_m = baris
                .iter()
                .filter(|b| b.detik >= CUKUP_DETIK)
                .take_while(|b| b.bagus)
                .last()
                .map(|b| b.sampai_m.unwrap_or(b.dari_m).min(terjauh.unwrap_or(0.0) as u32));
            let harap: u64 = titik.iter().map(|t| t.d.harap as u64).sum();
            let terima: u64 = titik.iter().map(|t| t.d.terima.min(t.d.harap) as u64).sum();
            HasilTeman {
                nama: nama.clone(),
                detik: titik.len() as u32,
                hilang_persen: persen(harap - terima, harap),
                jarak_bagus_m,
                jarak_terjauh_m: terjauh.map(|j| j.round() as u32),
                tanpa_jarak_detik: titik.iter().filter(|t| t.jarak.is_none()).count() as u32,
                putus_detik: titik.iter().filter(|t| t.d.terima == 0).count() as u32,
                putus_bersinyal_detik: titik.iter().filter(|t| t.d.terima == 0 && t.seluler).count() as u32,
                putus: hitung_putus(titik, b.mulai),
                baris,
            }
        })
        .collect();
    Some(Hasil {
        mulai_ms: b.mulai,
        lama_detik: (b.akhir.saturating_sub(b.mulai) / 1000) as u32,
        selesai_wajar: b.wajar,
        nama: b.nama,
        keterangan: b.keterangan,
        layar_mati_detik: b.denyut.iter().filter(|h| !h.layar).count() as u32,
        beku_kali: sela.len() as u32,
        beku_detik: (sela.iter().sum::<u64>() / 1000) as u32,
        kejadian: b.kejadian.iter().map(|(t, k)| format!("{} {k}", menit(t.saturating_sub(b.mulai) / 1000))).collect(),
        teman,
    })
}

fn menit(detik: u64) -> String {
    format!("{}:{:02}", detik / 60, detik % 60)
}

fn jarak_teks(b: &Baris) -> String {
    b.sampai_m.map_or(format!("{}+ m", b.dari_m), |s| format!("{}-{s} m", b.dari_m))
}

/// Ringkasan untuk dibagikan. Tidak berisi koordinat.
#[uniffi::export]
pub fn teks_hasil(h: Hasil) -> String {
    let mut s = String::new();
    let m = |v: Option<u32>| v.map_or("?".into(), |v| format!("{v} m"));
    let _ = writeln!(s, "Hasil tes Konvoiku, {} ({})", h.nama, h.keterangan);
    let _ = writeln!(s, "Lama {}, layar mati {}", menit(h.lama_detik as u64), menit(h.layar_mati_detik as u64));
    if !h.selesai_wajar {
        let _ = writeln!(s, "Aplikasi berhenti sendiri sebelum tes diselesaikan.");
    }
    if h.beku_kali > 0 {
        let _ = writeln!(s, "Aplikasi sempat dibekukan HP {} kali, total {} detik.", h.beku_kali, h.beku_detik);
    }
    for t in &h.teman {
        let _ = writeln!(s, "\nSuara dari {}: {:.1}% hilang dalam {}", t.nama, t.hilang_persen, menit(t.detik as u64));
        let _ = writeln!(s, "Bagus sampai {}, terjauh tersambung {}", m(t.jarak_bagus_m), m(t.jarak_terjauh_m));
        for b in &t.baris {
            let _ = writeln!(
                s,
                "{}: {} dtk, hilang {:.1}%, putus {} dtk, bolak-balik {} ms (buruk {} ms), sinyal {}",
                jarak_teks(b),
                b.detik,
                b.hilang_persen,
                b.putus_detik,
                atau(b.rtt_ms),
                atau(b.rtt_buruk_ms),
                atau(b.rssi),
            );
        }
        for p in &t.putus {
            let akhir = if p.tersambung_lagi {
                format!("tersambung lagi di {}", m(p.jarak_sambung_m))
            } else {
                "tidak tersambung lagi".into()
            };
            let _ = writeln!(
                s,
                "Putus di {} selama {} dtk, {akhir} (menit {})",
                m(p.jarak_putus_m),
                p.lama_detik,
                menit(p.mulai_detik as u64)
            );
        }
        if t.putus_detik > 0 {
            let _ = writeln!(
                s,
                "Total putus {} dtk, {} dtk di antaranya ada sinyal seluler",
                t.putus_detik, t.putus_bersinyal_detik
            );
        }
        if t.tanpa_jarak_detik > 0 {
            let _ = writeln!(s, "{} detik tanpa jarak karena GPS kosong", t.tanpa_jarak_detik);
        }
    }
    if !h.kejadian.is_empty() {
        let _ = writeln!(s, "\nKejadian:\n{}", h.kejadian.join("\n"));
    }
    s
}

/// Tabel per detik untuk dibagikan. Isinya jarak, bukan koordinat.
#[uniffi::export]
pub fn csv_hasil(jalan: String) -> String {
    let mut s = String::from(
        "detik,teman,jarak_m,harap,terima,bolak_balik_ms,penyangga_ms,ditambal,layar_nyala,sinyal_dbm,ada_seluler\n",
    );
    if let Some(b) = baca(&jalan) {
        for (nama, titik) in &b.teman {
            let nama = nama.replace([',', '"'], " ");
            for t in titik {
                let d = &t.d;
                let kosong = |v: Option<String>| v.unwrap_or_default();
                let _ = writeln!(
                    s,
                    "{},{nama},{},{},{},{},{},{},{},{},{}",
                    t.waktu.saturating_sub(b.mulai) / 1000,
                    kosong(t.jarak.map(|j| format!("{j:.1}"))),
                    d.harap,
                    d.terima,
                    kosong(d.rtt_ms.map(|v| v.to_string())),
                    d.penyangga_ms,
                    d.tambal,
                    t.layar as u8,
                    kosong(t.rssi.map(|v| v.to_string())),
                    t.seluler as u8,
                );
            }
        }
    }
    s
}

/// Menghitung paket suara satu teman tiap detik.
#[derive(Default)]
pub struct Penghitung {
    tertinggi: Option<u32>,
    sebelum: Option<u32>,
    terima: u32,
    putus: bool,
    terakhir: std::collections::VecDeque<(u32, u32)>,
}

/// 50 potongan suara per detik.
const PER_DETIK: u32 = 50;

impl Penghitung {
    pub fn masuk(&mut self, nomor: u32) {
        self.terima += 1;
        self.tertinggi = Some(self.tertinggi.map_or(nomor, |t| t.max(nomor)));
    }

    /// Dipanggil tiap detik. Hasilnya (diharapkan, diterima).
    pub fn detik(&mut self) -> (u32, u32) {
        let terima = std::mem::take(&mut self.terima);
        let harap = match (self.sebelum, self.tertinggi) {
            _ if terima == 0 => PER_DETIK,
            // Yang hilang selama putus sudah dihitung di detik-detik putusnya.
            (Some(a), Some(b)) if !self.putus => (b - a).max(terima),
            _ => terima,
        };
        self.putus = terima == 0;
        self.sebelum = self.tertinggi;
        self.terakhir.push_back((harap, terima));
        if self.terakhir.len() > 5 {
            self.terakhir.pop_front();
        }
        (harap, terima)
    }

    /// Persen hilang dalam 5 detik terakhir.
    pub fn hilang_persen(&self) -> u8 {
        let (h, t) = self.terakhir.iter().fold((0u64, 0u64), |(h, t), d| (h + d.0 as u64, t + d.1 as u64));
        persen(h - t, h).round() as u8
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn hitungan_per_detik() {
        let mut p = Penghitung::default();
        (0..50).for_each(|i| p.masuk(i));
        assert_eq!(p.detik(), (50, 50));
        (50..100).filter(|i| i % 5 != 0).for_each(|i| p.masuk(i));
        assert_eq!(p.detik(), (50, 40));
        assert_eq!(p.hilang_persen(), 10);
        for _ in 0..6 {
            assert_eq!(p.detik(), (50, 0));
        }
        assert_eq!(p.hilang_persen(), 100);
        // Setelah putus 6 detik, lompatan nomornya tidak dihitung dua kali.
        (400..430).for_each(|i| p.masuk(i));
        assert_eq!(p.detik(), (30, 30));
        (430..480).for_each(|i| p.masuk(i));
        assert_eq!(p.detik(), (50, 50));
    }

    /// Perjalanan buatan: menjauh 1 meter per detik sampai 150 m, putus di 120 m, lalu kembali.
    fn tulis(jalan: &str) {
        let t0 = 1_800_000_000_000;
        let mut c = Catatan::buat(jalan, t0, "Budi|x", "HP di saku").unwrap();
        c.teman(7, 70, "Sari");
        let jarak = |i: u64| if i < 150 { i } else { 300 - i } as f64;
        let pos = |i: u64, m: f64| Posisi {
            waktu_ms: t0 + i * 1000,
            lat_e7: ((m / 111_194.9) * 1e7) as i32,
            lon_e7: 1_068_000_000,
            ..Default::default()
        };
        for i in 0..300u64 {
            c.posisi_sendiri(&pos(i, 0.0));
            let m = jarak(i);
            let terima = if m >= 120.0 || (150..220).contains(&i) {
                0
            } else if m >= 75.0 {
                40
            } else {
                50
            };
            let d = Detik { harap: 50, terima, rtt_ms: (terima > 0).then_some(8 + m as u32), ..Default::default() };
            c.detik(7, t0 + i * 1000, &d);
            c.denyut(
                t0 + i * 1000 + if i > 250 { 9_000 } else { 0 },
                i < 30,
                80,
                Some(-40 - m as i32 / 3),
                Some(i % 2 == 0),
            );
        }
        // Posisi teman saat putus datang belakangan, setelah tersambung lagi.
        for i in (0..300).rev() {
            c.posisi_teman(7, &pos(i, jarak(i)));
        }
        c.kejadian(t0 + 5000, "Hotspot mati");
        c.selesai(t0 + 300_000);
    }

    #[test]
    fn hasil_menemukan_jarak_putus() {
        let f = std::env::temp_dir().join(format!("konvoiku-uji-{}", std::process::id()));
        let f = f.to_str().unwrap().to_string();
        tulis(&f);
        let h = baca_hasil(f.clone()).unwrap();
        assert!(h.selesai_wajar);
        assert_eq!((h.nama.as_str(), h.beku_kali, h.beku_detik), ("Budi x", 1, 10));
        assert_eq!(h.layar_mati_detik, 270);
        let t = &h.teman[0];
        assert_eq!((t.nama.as_str(), t.detik, t.tanpa_jarak_detik), ("Sari", 300, 0));
        assert_eq!(t.jarak_bagus_m, Some(75));
        assert_eq!(t.jarak_terjauh_m, Some(119));
        assert_eq!(t.putus.len(), 1);
        assert_eq!((t.putus_detik, t.putus_bersinyal_detik), (100, 50));
        let p = &t.putus[0];
        assert_eq!((p.mulai_detik, p.lama_detik, p.jarak_putus_m, p.jarak_sambung_m), (120, 100, Some(120), Some(80)));
        let b = t.baris.iter().find(|b| b.dari_m == 75).unwrap();
        assert!((b.hilang_persen - 20.0).abs() < 0.01 && !b.bagus);
        let teks = teks_hasil(h);
        assert!(teks.contains("Putus di 120 m selama 100 dtk, tersambung lagi di 80 m"), "{teks}");
        let csv = csv_hasil(f.clone());
        assert_eq!(csv.lines().count(), 301);
        assert!(!csv.contains("106.8") && !teks.contains("106.8"), "koordinat tidak boleh ikut");
        // Aplikasi dimatikan di tengah menulis: berkas terpotong di mana pun tetap bisa dibaca.
        let isi = std::fs::read(&f).unwrap();
        for potong in (60..isi.len()).step_by(997) {
            std::fs::write(&f, &isi[..potong]).unwrap();
            assert!(!baca_hasil(f.clone()).unwrap().selesai_wajar);
        }
        std::fs::remove_file(&f).unwrap();
        assert!(baca_hasil(f).is_none());
    }
}
