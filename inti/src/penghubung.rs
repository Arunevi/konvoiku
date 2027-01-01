//! Penghubung: meneruskan paket satu HP ke semua HP lain di rombongan.
//!
//! Di versi ini dia jalan di HP pusat. Kode yang sama nanti bisa jalan di server, tanpa kunci, karena yang
//! dibaca cuma kepala paketnya.

use crate::jalur::{Pengikat, buka_soket, ikat};
use crate::sandi::{Kepala, Kunci};
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const LUPA: Duration = Duration::from_secs(15);
const MAKSIMAL: usize = 16;

struct Anggota {
    alamat: SocketAddr,
    urut: u32,
    terakhir: Instant,
}

pub struct Penghubung {
    berhenti: Arc<AtomicBool>,
    utas: Option<JoinHandle<()>>,
    soket: UdpSocket,
    pub port: u16,
}

impl Penghubung {
    /// `kunci` ada di HP pusat, jadi orang luar yang menumpang WiFi tidak bisa ikut. Server nanti memakai `None`.
    pub fn mulai(port: u16, rombongan: [u8; 8], kunci: Option<Kunci>) -> io::Result<Self> {
        let soket = buka_soket(port)?;
        let port = soket.local_addr()?.port();
        let salinan = soket.try_clone()?;
        let berhenti = Arc::new(AtomicBool::new(false));
        let tanda = berhenti.clone();
        let utas = std::thread::Builder::new().name("penghubung".into()).spawn(move || {
            let mut anggota: HashMap<u64, Anggota> = HashMap::new();
            let mut wadah = [0; 2048];
            while !tanda.load(Ordering::Relaxed) {
                let (n, dari) = match soket.recv_from(&mut wadah) {
                    Ok(x) => x,
                    Err(e) => {
                        if !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        continue;
                    }
                };
                let paket = &wadah[..n];
                let Some(k) = Kepala::baca(paket).filter(|k| k.rombongan == rombongan) else { continue };
                if kunci.as_ref().is_some_and(|q| q.buka(paket).is_none()) {
                    continue;
                }
                let kini = Instant::now();
                match anggota.get_mut(&k.sesi) {
                    // Alamat hanya pindah untuk paket yang lebih baru, jadi paket lama yang diputar ulang tidak membelokkannya.
                    Some(a) if k.urut > a.urut => *a = Anggota { alamat: dari, urut: k.urut, terakhir: kini },
                    Some(a) if a.alamat == dari => a.terakhir = kini,
                    Some(_) => continue,
                    None => {
                        anggota.retain(|_, a| kini - a.terakhir < LUPA);
                        if anggota.len() >= MAKSIMAL {
                            continue;
                        }
                        anggota.insert(k.sesi, Anggota { alamat: dari, urut: k.urut, terakhir: kini });
                    }
                }
                for (_, a) in anggota.iter().filter(|(s, a)| **s != k.sesi && kini - a.terakhir < LUPA) {
                    let _ = soket.send_to(paket, a.alamat);
                }
            }
        })?;
        Ok(Self { berhenti, utas: Some(utas), soket: salinan, port })
    }

    /// Supaya jawabannya keluar lewat WiFi yang sama, walau WiFi itu tidak punya internet.
    pub fn ikat(&self, pengikat: &dyn Pengikat) {
        ikat(&self.soket, pengikat);
    }
}

impl Drop for Penghubung {
    fn drop(&mut self) {
        self.berhenti.store(true, Ordering::Relaxed);
        if let Some(u) = self.utas.take() {
            let _ = u.join();
        }
    }
}
