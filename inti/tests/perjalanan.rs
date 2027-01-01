//! Beberapa HP di satu komputer, lewat soket sungguhan, dengan "udara" buatan yang menghilangkan paket.

use konvoiku_inti::jalur::{Batas, Jalur};
use konvoiku_inti::kode::{Undangan, baca_kode, rahasia_baru, tulis_kode};
use konvoiku_inti::mesin::{Awal, Mesin};
use konvoiku_inti::suara::{SAMPEL, keras};
use konvoiku_inti::ukur::{baca_hasil, teks_hasil};
use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn berkas(nama: &str) -> String {
    std::env::temp_dir().join(format!("konvoiku-{}-{nama}", std::process::id())).to_str().unwrap().into()
}

fn hp(nama: &str, anggota: u64, rahasia: &[u8], uji: &str) -> (Arc<Mesin>, String) {
    let catatan = berkas(&format!("{uji}-{nama}"));
    let awal = Awal {
        nama: nama.into(),
        anggota,
        rahasia: rahasia.into(),
        catatan: catatan.clone(),
        keterangan: "uji".into(),
    };
    (Mesin::mulai(awal).unwrap(), catatan)
}

fn jam() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

/// Di antara HP teman dan HP pusat. Nilainya 0 sampai 1000 paket hilang per seribu.
struct Udara {
    hilang: AtomicU32,
    mati: AtomicBool,
    port: u16,
}

impl Udara {
    fn baru(pusat: u16, jeda: Duration) -> Arc<Self> {
        let luar = Arc::new(UdpSocket::bind("127.0.0.1:0").unwrap());
        luar.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
        let u = Arc::new(Self { hilang: 0.into(), mati: false.into(), port: luar.local_addr().unwrap().port() });
        let v = u.clone();
        std::thread::spawn(move || {
            let dalam = UdpSocket::bind("127.0.0.1:0").unwrap();
            dalam.set_read_timeout(Some(Duration::from_millis(1))).unwrap();
            let pusat: SocketAddr = ([127, 0, 0, 1], pusat).into();
            let mut teman = pusat;
            let mut antre: VecDeque<(Instant, bool, Vec<u8>)> = VecDeque::new();
            let (mut b, mut acak) = ([0; 2048], 0x9E37_79B9u32);
            while !v.mati.load(Relaxed) {
                for ke_pusat in [true, false] {
                    let s = if ke_pusat { &*luar } else { &dalam };
                    s.set_read_timeout(Some(Duration::from_millis(1))).unwrap();
                    while let Ok((n, dari)) = s.recv_from(&mut b) {
                        if ke_pusat {
                            teman = dari;
                        }
                        acak = acak.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        if (acak >> 16) % 1000 >= v.hilang.load(Relaxed) {
                            antre.push_back((Instant::now() + jeda, ke_pusat, b[..n].to_vec()));
                        }
                    }
                }
                while antre.front().is_some_and(|(t, ..)| *t <= Instant::now()) {
                    let (_, ke_pusat, p) = antre.pop_front().unwrap();
                    let _ = if ke_pusat { dalam.send_to(&p, pusat) } else { luar.send_to(&p, teman) };
                }
            }
        });
        u
    }
}

/// Mikrofon dan pengeras suara buatan: bicara terus, dan menghitung potongan yang terdengar.
struct Kepala {
    mati: Arc<AtomicBool>,
    dengar: Arc<Mutex<Vec<(u64, u8)>>>,
}

impl Kepala {
    fn pasang(m: &Arc<Mesin>, nada: f64) -> Self {
        let (mati, dengar) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(vec![])));
        let (m, a, d) = (m.clone(), mati.clone(), dengar.clone());
        std::thread::spawn(move || {
            let (mulai, mut i) = (Instant::now(), 0u32);
            while !a.load(Relaxed) {
                let pcm: Vec<u8> = (0..SAMPEL)
                    .flat_map(|k| {
                        let t = (i as usize * SAMPEL + k) as f64 / 16_000.0;
                        let g: f64 =
                            (1..16).map(|h| (std::f64::consts::TAU * nada * h as f64 * t).sin() / h as f64).sum();
                        ((g * 5000.0) as i16).to_le_bytes()
                    })
                    .collect();
                m.kirim_suara(pcm);
                let k: Vec<i16> = m.ambil_suara().as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
                assert_eq!(k.len(), SAMPEL);
                d.lock().unwrap().push((jam(), keras(&k)));
                i += 1;
                std::thread::sleep((mulai + Duration::from_millis(20) * i).saturating_duration_since(Instant::now()));
            }
        });
        Self { mati, dengar }
    }

    /// Persen potongan yang terdengar sejak saat tertentu.
    fn persen(&self, sejak: u64) -> f64 {
        let d = self.dengar.lock().unwrap();
        let v: Vec<bool> = d.iter().filter(|(t, _)| *t >= sejak).map(|(_, k)| *k > 30).collect();
        v.iter().filter(|b| **b).count() as f64 * 100.0 / v.len().max(1) as f64
    }
}

impl Drop for Kepala {
    fn drop(&mut self) {
        self.mati.store(true, Relaxed);
    }
}

fn tunggu(apa: &str, batas: u64, mut syarat: impl FnMut() -> bool) {
    let mulai = Instant::now();
    while !syarat() {
        assert!(mulai.elapsed() < Duration::from_secs(batas), "tidak terjadi dalam {batas} detik: {apa}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

const LAT: f64 = -6.175392;
const LON: f64 = 106.827153;
const METER: f64 = 1.0 / 111_194.9;

#[test]
fn menjauh_putus_lalu_kembali() {
    let rahasia = rahasia_baru();
    let (budi, catatan_budi) = hp("Budi", 1, &rahasia, "jauh");
    let port = budi.jadi_pusat(0).unwrap();
    let udara = Udara::baru(port, Duration::from_millis(4));
    let u =
        Undangan { rahasia, port: udara.port, alamat: vec!["127.0.0.1".into()], wifi: None, nama_pusat: "Budi".into() };
    let u = baca_kode(tulis_kode(u)).unwrap();
    let (sari, catatan_sari) = hp("Sari", 2, &u.rahasia, "jauh");
    sari.sambung(u.alamat.clone(), u.port, None).unwrap();
    let (kb, ks) = (Kepala::pasang(&budi, 130.0), Kepala::pasang(&sari, 210.0));

    // 3 meter per detik: diam 12 detik di 10 m, menjauh sampai 118 m, lalu kembali ke 10 m.
    let mulai = jam();
    let jarak = |d: i64| match d {
        ..12 => 10.0,
        12..48 => 10.0 + (d - 12) as f64 * 3.0,
        48..84 => 118.0 - (d - 48) as f64 * 3.0,
        _ => 10.0,
    };
    let (mut disambung, mut dekat) = (false, 0.0);
    for d in 0..90i64 {
        let m = jarak(d);
        let hilang = if m > 90.0 {
            1000
        } else if m > 60.0 {
            200
        } else {
            3
        };
        udara.hilang.store(hilang, Relaxed);
        // WiFi-nya tersambung ulang 4 detik setelah kembali dalam jangkauan, dengan alamat baru.
        if d > 48 && m <= 90.0 && !disambung {
            udara.hilang.store(1000, Relaxed);
            if m <= 78.0 {
                sari.sambung(u.alamat.clone(), u.port, None).unwrap();
                disambung = true;
            }
        }
        // Jam GPS lebih cepat 7 detik dari jam HP.
        let gps = mulai + d as u64 * 1000 + 7_000;
        budi.posisi(LAT, LON, 4.0, 0.0, None, gps);
        sari.posisi(LAT + m * METER, LON, 4.0, 3.0, Some(0.0), gps);
        budi.keadaan_hp(Some(80), false, None, Some(true));
        if d == 11 {
            dekat = ks.persen(mulai + 3_000);
            let s = &budi.status()[0];
            assert_eq!((s.nama.as_str(), s.tersambung, s.baterai), ("Sari", true, None));
            assert!((s.jarak_m.unwrap() - 10.0).abs() < 0.5, "{s:?}");
            assert!(s.rtt_ms.unwrap() < 60 && s.hilang_persen <= 3 && s.didengar_persen.unwrap() >= 97, "{s:?}");
        }
        if d == 46 {
            let s = &budi.status()[0];
            assert!(!s.tersambung && s.hilang_persen == 100 && s.umur_posisi_ms.unwrap() > 4_000, "{s:?}");
        }
        std::thread::sleep(Duration::from_millis((mulai + (d as u64 + 1) * 1000).saturating_sub(jam())));
    }
    assert!(dekat > 97.0, "suara dari dekat: {dekat}%");
    assert!(kb.persen(jam() - 4_000) > 97.0, "suara setelah kembali");
    drop((kb, ks));
    sari.berhenti();
    tunggu("Sari keluar dari daftar", 2, || budi.status().is_empty());
    budi.berhenti();
    udara.mati.store(true, Relaxed);

    for (c, dari) in [(catatan_budi, "Sari"), (catatan_sari, "Budi")] {
        let h = baca_hasil(c.clone()).unwrap();
        println!("{}", teks_hasil(h.clone()));
        let t = &h.teman[0];
        assert!(h.selesai_wajar && h.beku_kali == 0);
        assert_eq!((h.teman.len(), t.nama.as_str()), (1, dari));
        // Posisi selama putus menyusul setelah tersambung, jadi jarak putusnya tetap diketahui.
        assert!(t.tanpa_jarak_detik <= 6, "{} detik tanpa jarak", t.tanpa_jarak_detik);
        assert_eq!(t.putus.len(), 1);
        let p = &t.putus[0];
        assert!((85..=97).contains(&p.jarak_putus_m.unwrap()), "{p:?}");
        assert!((70..=80).contains(&p.jarak_sambung_m.unwrap()), "{p:?}");
        assert_eq!(t.jarak_bagus_m, Some(50));
        let b = t.baris.iter().find(|b| b.dari_m == 75).unwrap();
        assert!((10.0..30.0).contains(&b.hilang_persen), "{b:?}");
        std::fs::remove_file(c).unwrap();
    }
}

#[test]
fn empat_hp_saling_dengar_dan_orang_luar_tidak() {
    let rahasia = rahasia_baru();
    let (budi, _) = hp("Budi", 1, &rahasia, "tiga");
    let port = budi.jadi_pusat(0).unwrap();
    let (sari, _) = hp("Sari", 2, &rahasia, "tiga");
    let (andi, _) = hp("Andi", 3, &rahasia, "tiga");
    let (dewi, _) = hp("Dewi", 5, &rahasia, "tiga");
    let (asing, _) = hp("Asing", 4, &rahasia_baru(), "tiga");
    for m in [&sari, &andi, &dewi, &asing] {
        m.sambung(vec!["127.0.0.1".into()], port, None).unwrap();
    }
    let semua = [&budi, &sari, &andi, &dewi, &asing].map(|m| Kepala::pasang(m, 150.0));
    let nama = |m: &Mesin| m.status().into_iter().map(|t| t.nama).collect::<Vec<_>>();
    tunggu("semua saling lihat", 5, || {
        nama(&budi) == ["Andi", "Dewi", "Sari"]
            && nama(&sari) == ["Andi", "Budi", "Dewi"]
            && nama(&andi) == ["Budi", "Dewi", "Sari"]
            && nama(&dewi) == ["Andi", "Budi", "Sari"]
    });
    assert!(sari.status()[1].pusat && !sari.status()[0].pusat);
    let sejak = jam() + 500;
    budi.bisu(true);
    std::thread::sleep(Duration::from_secs(4));
    assert!(semua[..4].iter().all(|k| k.persen(sejak) > 95.0));
    assert!(sari.status()[1].bisu && sari.status()[1].keras < 5 && sari.status()[0].keras > 50);
    assert!(sari.status()[1].hilang_persen < 5, "bisu tidak boleh terhitung hilang");
    assert!(nama(&asing).is_empty() && semua[4].persen(0) == 0.0);

    // Andi menutup aplikasinya tanpa pamit, lalu membuka lagi: tetap satu Andi.
    let (andi2, _) = hp("Andi", 3, &rahasia, "tiga-lagi");
    andi2.sambung(vec!["127.0.0.1".into()], port, None).unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(nama(&budi), ["Andi", "Dewi", "Sari"]);
}

/// Seperti LoRa: paket kecil, jarang, dan tetap sampai saat hotspot putus.
struct JalurLambat {
    masuk: Arc<Mutex<VecDeque<Vec<u8>>>>,
    keluar: Arc<Mutex<VecDeque<Vec<u8>>>>,
    kiriman: Arc<Mutex<Vec<(Instant, usize)>>>,
}

const UKURAN: usize = 100;
/// Aslinya 30 detik. Dipercepat sepuluh kali supaya ujinya singkat.
const JEDA: Duration = Duration::from_secs(3);

impl Jalur for JalurLambat {
    fn batas(&self) -> Batas {
        Batas { ukuran: UKURAN, jeda: JEDA }
    }
    fn kirim(&self, paket: &[u8]) {
        self.kiriman.lock().unwrap().push((Instant::now(), paket.len()));
        self.keluar.lock().unwrap().push_back(paket.to_vec());
    }
    fn terima(&self, wadah: &mut [u8]) -> Option<usize> {
        let Some(p) = self.masuk.lock().unwrap().pop_front() else {
            std::thread::sleep(Duration::from_millis(50));
            return None;
        };
        wadah[..p.len()].copy_from_slice(&p);
        Some(p.len())
    }
}

#[test]
fn posisi_tetap_sampai_lewat_jalur_lambat() {
    let rahasia = rahasia_baru();
    let (budi, _) = hp("Budi", 1, &rahasia, "lambat");
    let port = budi.jadi_pusat(0).unwrap();
    let udara = Udara::baru(port, Duration::ZERO);
    let (sari, _) = hp("Sari", 2, &rahasia, "lambat");
    sari.sambung(vec!["127.0.0.1".into()], udara.port, None).unwrap();
    let (a, b, kiriman) = (Arc::default(), Arc::default(), Arc::new(Mutex::new(vec![])));
    let ujung = |masuk: &Arc<_>, keluar: &Arc<_>| {
        Arc::new(JalurLambat { masuk: Arc::clone(masuk), keluar: Arc::clone(keluar), kiriman: kiriman.clone() })
    };
    budi.tambah_jalur(ujung(&a, &b)).unwrap();
    sari.tambah_jalur(ujung(&b, &a)).unwrap();
    let _k = (Kepala::pasang(&budi, 130.0), Kepala::pasang(&sari, 210.0));
    let maju = |m: f64| {
        budi.posisi(LAT, LON, 4.0, 0.0, None, jam());
        sari.posisi(LAT + m * METER, LON, 4.0, 3.0, None, jam());
        std::thread::sleep(Duration::from_secs(1));
    };
    (0..3).for_each(|_| maju(20.0));
    let s = &budi.status()[0];
    assert!(s.tersambung && !s.lewat_lambat && (s.jarak_m.unwrap() - 20.0).abs() < 1.0);

    udara.hilang.store(1000, Relaxed);
    (0..9).for_each(|i| maju(200.0 + i as f64));
    let s = &budi.status()[0];
    assert!(!s.tersambung, "suara memang putus");
    assert!(s.lewat_lambat && s.jarak_m.unwrap() > 200.0, "{s:?}");
    assert!(s.umur_posisi_ms.unwrap() < 4_500, "{s:?}");

    udara.hilang.store(0, Relaxed);
    (0..3).for_each(|_| maju(30.0));
    let s = &budi.status()[0];
    assert!(s.tersambung && !s.lewat_lambat && (s.jarak_m.unwrap() - 30.0).abs() < 1.0, "{s:?}");
    let k = kiriman.lock().unwrap();
    assert!(k.iter().all(|(_, n)| *n <= UKURAN));
    assert!(k.len() <= 2 * 6, "jatah jalur lambat terlewati: {} kiriman dalam 15 detik", k.len());
    udara.mati.store(true, Relaxed);
}
