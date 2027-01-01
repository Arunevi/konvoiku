//! Mesin perjalanan: menyatukan jalur, suara, lokasi, dan catatan ukur.

use crate::jalur::{Jalur, JalurUdp, Pengikat};
use crate::lokasi::{PER_PAKET, Riwayat, arah_derajat, jarak_m};
use crate::paket::{Dengar, Isi, Kabar, Posisi, Ringkas};
use crate::penghubung::Penghubung;
use crate::sandi::{Kunci, PANJANG_RAHASIA, PenahanUlang, acak};
use crate::suara::{Pengode, Penyangga, SAMPEL, keras};
use crate::ukur::{Catatan, Detik, Penghitung};
use std::collections::{BTreeSet, HashMap};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DIANGGAP_PUTUS: Duration = Duration::from_secs(3);
const SUSULAN_PER_DETIK: usize = 4;

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MesinSalah {
    #[error("Kode rombongannya tidak lengkap.")]
    Rahasia,
    #[error("Tidak bisa membuka sambungan: {0}")]
    Soket(String),
    #[error("Tidak bisa menyimpan catatan: {0}")]
    Catatan(String),
}

#[derive(Clone, uniffi::Record)]
pub struct Awal {
    pub nama: String,
    pub anggota: u64,
    pub rahasia: Vec<u8>,
    pub catatan: String,
    pub keterangan: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct StatusTeman {
    pub anggota: u64,
    pub nama: String,
    pub tersambung: bool,
    /// Milidetik sejak paket terakhir datang.
    pub diam_ms: u64,
    pub umur_posisi_ms: Option<u64>,
    /// Posisinya datang lewat jalur lambat, misalnya LoRa nanti.
    pub lewat_lambat: bool,
    pub jarak_m: Option<f64>,
    /// Derajat dari utara.
    pub arah: Option<f64>,
    pub laju_kmh: Option<f64>,
    pub baterai: Option<u8>,
    pub bisu: bool,
    pub pusat: bool,
    pub hilang_persen: u8,
    /// Seberapa banyak suaraku yang sampai di dia.
    pub didengar_persen: Option<u8>,
    pub rtt_ms: Option<u32>,
    pub penyangga_ms: u32,
    pub keras: u8,
}

struct Teman {
    kabar: Option<Kabar>,
    penahan: PenahanUlang,
    /// Paket terakhir lewat jalur cepat. Jalur lambat tidak dihitung, karena tidak bisa membawa suara.
    terakhir: Option<Instant>,
    penyangga: Penyangga,
    penghitung: Penghitung,
    posisi: Option<(Posisi, Instant)>,
    lewat_lambat: bool,
    posisi_sampai: Option<u16>,
    posisi_lompat: BTreeSet<u16>,
    rtt_detik: Option<u32>,
    rtt: Option<u32>,
    tambal: u32,
    keras: u8,
}

impl Teman {
    fn baru() -> Self {
        Self {
            kabar: None,
            penahan: PenahanUlang::default(),
            terakhir: None,
            penyangga: Penyangga::default(),
            penghitung: Penghitung::default(),
            posisi: None,
            lewat_lambat: false,
            posisi_sampai: None,
            posisi_lompat: BTreeSet::new(),
            rtt_detik: None,
            rtt: None,
            tambal: 0,
            keras: 0,
        }
    }

    fn tersambung(&self) -> bool {
        self.terakhir.is_some_and(|t| t.elapsed() < DIANGGAP_PUTUS)
    }

    /// `true` kalau posisi ini belum pernah diterima.
    fn terima_posisi(&mut self, p: &Posisi, lambat: bool) -> bool {
        let sampai = self.posisi_sampai.get_or_insert(p.nomor - 1);
        if p.nomor <= *sampai || !self.posisi_lompat.insert(p.nomor) {
            return false;
        }
        while self.posisi_lompat.remove(&(*sampai + 1)) {
            *sampai += 1;
        }
        if self.posisi.is_none_or(|(lama, _)| p.nomor > lama.nomor) {
            self.posisi = Some((*p, Instant::now()));
            self.lewat_lambat = lambat;
        }
        true
    }
}

struct Keadaan {
    teman: HashMap<u64, Teman>,
    riwayat: Riwayat,
    catatan: Catatan,
    baterai: u8,
    layar: bool,
    rssi: Option<i32>,
    seluler: Option<bool>,
    bisu: bool,
    pusat: bool,
    /// Selisih jam GPS dengan jam HP. Yang terbesar paling dekat dengan yang benar, karena posisi selalu datang terlambat.
    selisih_gps: Option<i64>,
}

struct Dalam {
    kunci: Kunci,
    sesi: u64,
    nama: String,
    anggota: u64,
    urut: AtomicU32,
    nomor_suara: AtomicU32,
    pengode: Mutex<Pengode>,
    jalur: Mutex<DaftarJalur>,
    keadaan: Mutex<Keadaan>,
    mulai: Instant,
    terkirim: AtomicU64,
    bisu: AtomicBool,
}

#[derive(Default)]
struct DaftarJalur {
    lokal: Option<Arc<dyn Jalur>>,
    /// Jalur lain, dengan saat boleh mengirim lagi.
    lain: Vec<(Arc<dyn Jalur>, Instant)>,
}

fn jam_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Dalam {
    fn bungkus(&self, isi: &Isi) -> Vec<u8> {
        self.kunci.kunci(self.sesi, self.urut.fetch_add(1, Relaxed) + 1, &isi.tulis())
    }

    /// Lewat semua jalur cepat sekaligus. Yang dobel dibuang penerima.
    fn kirim(&self, isi: &Isi) {
        let paket = self.bungkus(isi);
        let d = self.jalur.lock().unwrap();
        for j in d.lokal.iter().chain(d.lain.iter().map(|(j, _)| j)) {
            let b = j.batas();
            if b.jeda.is_zero() && paket.len() <= b.ukuran {
                j.kirim(&paket);
            }
        }
        self.terkirim.fetch_add(1, Relaxed);
    }

    fn kirim_lambat(&self, posisi: Ringkas) {
        let kini = Instant::now();
        for (j, lanjut) in self.jalur.lock().unwrap().lain.iter_mut() {
            let b = j.batas();
            if b.jeda.is_zero() || kini < *lanjut {
                continue;
            }
            let paket = self.bungkus(&Isi::Posisi(vec![posisi]));
            if paket.len() <= b.ukuran {
                j.kirim(&paket);
                *lanjut = kini + b.jeda;
            }
        }
    }

    fn terima(&self, paket: &[u8], lambat: bool) {
        let Some((kepala, isi)) = self.kunci.buka(paket) else { return };
        if kepala.sesi == self.sesi {
            return;
        }
        let Some(isi) = Isi::baca(&isi) else { return };
        let mut k = self.keadaan.lock().unwrap();
        let Keadaan { teman, catatan, selisih_gps, .. } = &mut *k;
        if matches!(isi, Isi::Pamit) {
            if teman.remove(&kepala.sesi).is_some() {
                catatan.kejadian(jam_ms(), "Satu teman keluar dari rombongan");
            }
            return;
        }
        let t = teman.entry(kepala.sesi).or_insert_with(Teman::baru);
        if !t.penahan.baru(kepala.urut) {
            return;
        }
        if !lambat {
            t.terakhir = Some(Instant::now());
        }
        match isi {
            Isi::Suara { nomor, data } => {
                t.penghitung.masuk(nomor);
                t.penyangga.masuk(nomor, data);
            }
            Isi::Posisi(semua) => {
                // Yang terbaru ada di depan, dan dia yang menentukan awal hitungan untuk teman baru.
                let sekitar = jam_ms().saturating_add_signed(selisih_gps.unwrap_or(0));
                for p in semua.iter().map(|r| Posisi::dari(r, sekitar)).filter(|p| p.nomor > 0) {
                    if t.terima_posisi(&p, lambat) {
                        catatan.posisi_teman(kepala.sesi, &p);
                    }
                }
            }
            Isi::Kabar(kabar) => {
                let baru = t.kabar.as_ref().is_none_or(|l| l.nama != kabar.nama || l.anggota != kabar.anggota);
                let anggota = kabar.anggota;
                if baru {
                    catatan.teman(kepala.sesi, anggota, &kabar.nama);
                }
                t.kabar = Some(kabar);
                if baru {
                    // Orang yang sama membuka ulang aplikasinya, jadi sesi lamanya diganti.
                    teman.retain(|s, t| *s == kepala.sesi || t.kabar.as_ref().is_none_or(|k| k.anggota != anggota));
                }
            }
            Isi::Gema { t } => {
                drop(k);
                self.kirim(&Isi::Pantul { untuk: kepala.sesi, t });
            }
            Isi::Pantul { untuk, t: dikirim } if untuk == self.sesi => {
                let ms = (self.mulai.elapsed().as_micros() as u64).saturating_sub(dikirim) / 1000;
                if ms < 10_000 {
                    (t.rtt, t.rtt_detik) = (Some(ms as u32), Some(ms as u32));
                }
            }
            Isi::Pantul { .. } | Isi::Pamit => {}
        }
    }

    fn tiap_detik(&self) {
        let mut posisi = None;
        let mut kirim = vec![Isi::Gema { t: self.mulai.elapsed().as_micros() as u64 }];
        {
            let mut k = self.keadaan.lock().unwrap();
            let k = &mut *k;
            // Hitungan detik ini mewakili tengah-tengahnya.
            let waktu = (jam_ms() as i64 + k.selisih_gps.unwrap_or(0) - 500) as u64;
            let mut dengar = vec![];
            for (sesi, t) in k.teman.iter_mut().filter(|(_, t)| t.kabar.is_some()) {
                let (harap, terima) = t.penghitung.detik();
                let tambal = t.penyangga.hitungan.tambal;
                let d = Detik {
                    harap,
                    terima,
                    rtt_ms: t.rtt_detik.take(),
                    penyangga_ms: t.penyangga.kedalaman_ms(),
                    tambal: tambal - std::mem::replace(&mut t.tambal, tambal),
                };
                k.catatan.detik(*sesi, waktu, &d);
                dengar.push(Dengar {
                    sesi: *sesi,
                    hilang_persen: t.penghitung.hilang_persen(),
                    posisi_sampai: t.posisi_sampai.unwrap_or(0),
                });
            }
            k.catatan.denyut(waktu, k.layar, k.baterai, k.rssi, k.seluler);
            k.catatan.simpan();
            kirim.push(Isi::Kabar(Kabar {
                anggota: self.anggota,
                nama: self.nama.clone(),
                baterai: k.baterai,
                bisu: k.bisu,
                pusat: k.pusat,
                dengar,
            }));
            if let Some(terbaru) = k.riwayat.terbaru() {
                let sampai = k
                    .teman
                    .values()
                    .filter(|t| t.tersambung())
                    .filter_map(|t| {
                        t.kabar.as_ref()?.dengar.iter().find(|d| d.sesi == self.sesi).map(|d| d.posisi_sampai)
                    })
                    .filter(|s| *s > 0)
                    .min();
                posisi = Some(terbaru.ringkas());
                let mut satu = vec![terbaru.ringkas()];
                let susulan = sampai.map_or(&[][..], |s| k.riwayat.susulan(s, PER_PAKET * SUSULAN_PER_DETIK));
                let mut bagian = susulan.chunks(PER_PAKET).map(|b| b.iter().map(Posisi::ringkas).collect::<Vec<_>>());
                satu.extend(bagian.next().unwrap_or_default());
                kirim.push(Isi::Posisi(satu));
                kirim.extend(bagian.map(Isi::Posisi));
            }
        }
        kirim.iter().for_each(|i| self.kirim(i));
        if let Some(p) = posisi {
            self.kirim_lambat(p);
        }
    }
}

/// Utas yang terus mendengarkan satu jalur.
fn dengarkan(dalam: &Arc<Dalam>, jalur: Arc<dyn Jalur>) -> Result<UtasJalur, MesinSalah> {
    let berhenti = Arc::new(AtomicBool::new(false));
    let (d, b) = (dalam.clone(), berhenti.clone());
    let lambat = !jalur.batas().jeda.is_zero();
    let utas = std::thread::Builder::new()
        .name("jalur".into())
        .spawn(move || {
            let mut wadah = [0; 2048];
            while !b.load(Relaxed) {
                if let Some(n) = jalur.terima(&mut wadah) {
                    d.terima(&wadah[..n], lambat);
                }
            }
        })
        .map_err(|e| MesinSalah::Soket(e.to_string()))?;
    Ok(UtasJalur { berhenti, utas: Some(utas) })
}

struct UtasJalur {
    berhenti: Arc<AtomicBool>,
    utas: Option<JoinHandle<()>>,
}

impl Drop for UtasJalur {
    fn drop(&mut self) {
        self.berhenti.store(true, Relaxed);
        if let Some(u) = self.utas.take() {
            let _ = u.join();
        }
    }
}

/// Satu perjalanan, dari mulai sampai selesai.
#[derive(uniffi::Object)]
pub struct Mesin {
    dalam: Arc<Dalam>,
    penghubung: Mutex<Option<Penghubung>>,
    lokal: Mutex<Option<UtasJalur>>,
    lain: Mutex<Vec<UtasJalur>>,
    detak: Mutex<Option<UtasJalur>>,
}

#[uniffi::export]
impl Mesin {
    #[uniffi::constructor]
    pub fn mulai(awal: Awal) -> Result<Arc<Self>, MesinSalah> {
        let rahasia: [u8; PANJANG_RAHASIA] = awal.rahasia.as_slice().try_into().map_err(|_| MesinSalah::Rahasia)?;
        let catatan = Catatan::buat(&awal.catatan, jam_ms(), &awal.nama, &awal.keterangan)
            .map_err(|e| MesinSalah::Catatan(e.to_string()))?;
        let dalam = Arc::new(Dalam {
            kunci: Kunci::dari_rahasia(&rahasia),
            sesi: u64::from_be_bytes(acak()),
            nama: awal.nama,
            anggota: awal.anggota,
            urut: AtomicU32::new(0),
            nomor_suara: AtomicU32::new(0),
            pengode: Mutex::new(Pengode::baru()),
            jalur: Mutex::new(DaftarJalur::default()),
            keadaan: Mutex::new(Keadaan {
                teman: HashMap::new(),
                riwayat: Riwayat::default(),
                catatan,
                baterai: 255,
                layar: true,
                rssi: None,
                seluler: None,
                bisu: false,
                pusat: false,
                selisih_gps: None,
            }),
            mulai: Instant::now(),
            terkirim: AtomicU64::new(0),
            bisu: AtomicBool::new(false),
        });
        let berhenti = Arc::new(AtomicBool::new(false));
        let (d, b) = (dalam.clone(), berhenti.clone());
        let utas = std::thread::Builder::new()
            .name("detak".into())
            .spawn(move || {
                let mut lanjut = Instant::now() + Duration::from_secs(1);
                while !b.load(Relaxed) {
                    let kini = Instant::now();
                    if kini < lanjut {
                        std::thread::sleep((lanjut - kini).min(Duration::from_millis(100)));
                        continue;
                    }
                    d.tiap_detik();
                    // Kalau HP sempat tidur, detik yang terlewat tidak dikejar. Celahnya kelihatan di catatan.
                    lanjut += Duration::from_secs(1);
                    if lanjut < Instant::now() {
                        lanjut = Instant::now() + Duration::from_secs(1);
                    }
                }
            })
            .map_err(|e| MesinSalah::Soket(e.to_string()))?;
        Ok(Arc::new(Self {
            dalam,
            penghubung: Mutex::new(None),
            lokal: Mutex::new(None),
            lain: Mutex::new(vec![]),
            detak: Mutex::new(Some(UtasJalur { berhenti, utas: Some(utas) })),
        }))
    }

    /// Menjadikan HP ini pusat. Hasilnya nomor port untuk kode QR.
    pub fn jadi_pusat(&self, port: u16) -> Result<u16, MesinSalah> {
        let buka = |p| Penghubung::mulai(p, self.dalam.kunci.rombongan, Some(self.dalam.kunci.clone()));
        let p = buka(port).or_else(|_| buka(0)).map_err(|e| MesinSalah::Soket(e.to_string()))?;
        let port = p.port;
        *self.penghubung.lock().unwrap() = Some(p);
        self.dalam.keadaan.lock().unwrap().pusat = true;
        self.sambung(vec![Ipv4Addr::LOCALHOST.to_string()], port, None)?;
        Ok(port)
    }

    /// Dipakai HP pusat yang menumpang WiFi lain, misalnya router tanpa internet.
    pub fn ikat_pusat(&self, pengikat: Arc<dyn Pengikat>) {
        if let Some(p) = self.penghubung.lock().unwrap().as_ref() {
            p.ikat(&*pengikat);
        }
    }

    /// Menyambung ke HP pusat. Dipanggil lagi tiap kali WiFi-nya tersambung ulang.
    pub fn sambung(
        &self,
        alamat: Vec<String>,
        port: u16,
        pengikat: Option<Arc<dyn Pengikat>>,
    ) -> Result<(), MesinSalah> {
        let sasaran: Vec<SocketAddr> =
            alamat.iter().filter_map(|a| a.parse::<Ipv4Addr>().ok()).map(|a| (a, port).into()).collect();
        let jalur: Arc<dyn Jalur> =
            Arc::new(JalurUdp::baru(sasaran, pengikat.as_deref()).map_err(|e| MesinSalah::Soket(e.to_string()))?);
        self.dalam.jalur.lock().unwrap().lokal = Some(jalur.clone());
        *self.lokal.lock().unwrap() = Some(dengarkan(&self.dalam, jalur)?);
        Ok(())
    }

    /// 20 milidetik dari mikrofon: 320 sampel 16 bit, 16 kHz, satu saluran.
    pub fn kirim_suara(&self, pcm: Vec<u8>) {
        let mut p = [0i16; SAMPEL];
        // Saat bisu, yang dikirim keheningan. Paketnya tetap ada, jadi catatan ukurnya tidak bolong.
        if !self.dalam.bisu.load(Relaxed) {
            p.iter_mut().zip(pcm.as_chunks().0).for_each(|(s, b)| *s = i16::from_le_bytes(*b));
        }
        let mut pengode = self.dalam.pengode.lock().unwrap();
        let data = pengode.kode(&p);
        let nomor = self.dalam.nomor_suara.fetch_add(1, Relaxed);
        self.dalam.kirim(&Isi::Suara { nomor, data });
    }

    /// 20 milidetik berikutnya untuk pengeras suara, campuran semua teman.
    pub fn ambil_suara(&self) -> Vec<u8> {
        let mut campur = [0i32; SAMPEL];
        let mut satu = [0i16; SAMPEL];
        for t in self.dalam.keadaan.lock().unwrap().teman.values_mut() {
            if t.penyangga.ambil(&mut satu) {
                t.keras = keras(&satu).max(t.keras.saturating_sub(4));
                campur.iter_mut().zip(&satu).for_each(|(c, s)| *c += *s as i32);
            } else {
                t.keras = t.keras.saturating_sub(10);
            }
        }
        campur.iter().flat_map(|c| (*c).clamp(-32768, 32767).to_le_bytes()[..2].to_vec()).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn posisi(&self, lat: f64, lon: f64, akurasi_m: f32, laju_mps: f32, arah: Option<f32>, waktu_gps_ms: u64) {
        let p = Posisi {
            nomor: 0,
            waktu_ms: waktu_gps_ms,
            lat_e7: (lat * 1e7).round() as i32,
            lon_e7: (lon * 1e7).round() as i32,
            akurasi_m: akurasi_m.round() as u8,
            laju_kmh: (laju_mps * 3.6).round() as u8,
            arah: (arah.unwrap_or(0.0) / 360.0 * 256.0).round() as i32 as u8,
        };
        let mut k = self.dalam.keadaan.lock().unwrap();
        if k.riwayat.terbaru().is_some_and(|l| l.waktu_ms >= p.waktu_ms) {
            return;
        }
        let selisih = waktu_gps_ms as i64 - jam_ms() as i64;
        k.selisih_gps = Some(k.selisih_gps.map_or(selisih, |s| s.max(selisih)));
        k.riwayat.tambah(p);
        k.catatan.posisi_sendiri(&p);
    }

    pub fn keadaan_hp(&self, baterai: Option<u8>, layar_nyala: bool, rssi: Option<i32>, seluler: Option<bool>) {
        let mut k = self.dalam.keadaan.lock().unwrap();
        (k.baterai, k.layar, k.rssi, k.seluler) = (baterai.unwrap_or(255), layar_nyala, rssi, seluler);
    }

    pub fn bisu(&self, ya: bool) {
        self.dalam.bisu.store(ya, Relaxed);
        self.dalam.keadaan.lock().unwrap().bisu = ya;
    }

    /// Mencatat kejadian di HP, misalnya hotspot mati, supaya ikut muncul di hasil.
    pub fn kejadian(&self, teks: String) {
        self.dalam.keadaan.lock().unwrap().catatan.kejadian(jam_ms(), &teks);
    }

    pub fn status(&self) -> Vec<StatusTeman> {
        let k = self.dalam.keadaan.lock().unwrap();
        let aku = k.riwayat.terbaru().map(|p| (p.lat(), p.lon()));
        let mut s: Vec<StatusTeman> = k
            .teman
            .values()
            .filter_map(|t| {
                let kabar = t.kabar.as_ref()?;
                let titik = t.posisi.map(|(p, _)| (p.lat(), p.lon()));
                let pasang = aku.zip(titik);
                Some(StatusTeman {
                    anggota: kabar.anggota,
                    nama: kabar.nama.clone(),
                    tersambung: t.tersambung(),
                    diam_ms: t.terakhir.map_or(u64::MAX >> 1, |t| t.elapsed().as_millis() as u64),
                    umur_posisi_ms: t.posisi.map(|(_, kapan)| kapan.elapsed().as_millis() as u64),
                    lewat_lambat: t.lewat_lambat,
                    jarak_m: pasang.map(|(a, b)| jarak_m(a, b)),
                    arah: pasang.map(|(a, b)| arah_derajat(a, b)),
                    laju_kmh: t.posisi.map(|(p, _)| p.laju_kmh as f64),
                    baterai: Some(kabar.baterai).filter(|b| *b <= 100),
                    bisu: kabar.bisu,
                    pusat: kabar.pusat,
                    hilang_persen: if t.tersambung() { t.penghitung.hilang_persen() } else { 100 },
                    didengar_persen: kabar
                        .dengar
                        .iter()
                        .find(|d| d.sesi == self.dalam.sesi)
                        .map(|d| 100 - d.hilang_persen.min(100)),
                    rtt_ms: t.rtt,
                    penyangga_ms: t.penyangga.kedalaman_ms(),
                    keras: t.keras,
                })
            })
            .collect();
        s.sort_by(|a, b| a.nama.cmp(&b.nama).then(a.anggota.cmp(&b.anggota)));
        s
    }

    /// Mengakhiri perjalanan. Setelah ini mesinnya tidak dipakai lagi.
    pub fn berhenti(&self) {
        let Some(detak) = self.detak.lock().unwrap().take() else { return };
        drop(detak);
        // Diulang karena satu paket bisa hilang.
        for _ in 0..3 {
            self.dalam.kirim(&Isi::Pamit);
            std::thread::sleep(Duration::from_millis(20));
        }
        self.dalam.keadaan.lock().unwrap().catatan.selesai(jam_ms());
        *self.dalam.jalur.lock().unwrap() = DaftarJalur::default();
        drop(std::mem::take(&mut *self.lain.lock().unwrap()));
        drop(self.lokal.lock().unwrap().take());
        drop(self.penghubung.lock().unwrap().take());
    }
}

impl Mesin {
    /// Menambah jalur di samping hotspot, misalnya LoRa atau internet nanti.
    pub fn tambah_jalur(&self, jalur: Arc<dyn Jalur>) -> Result<(), MesinSalah> {
        let utas = dengarkan(&self.dalam, jalur.clone())?;
        self.dalam.jalur.lock().unwrap().lain.push((jalur, Instant::now()));
        self.lain.lock().unwrap().push(utas);
        Ok(())
    }
}

impl Drop for Mesin {
    fn drop(&mut self) {
        self.berhenti();
    }
}
