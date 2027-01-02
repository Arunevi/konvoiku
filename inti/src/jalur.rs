//! Jalur: satu cara mengantar paket ke rombongan.
//!
//! Inti hanya mengenal sifat `Jalur`. Jalur pertama adalah UDP lewat WiFi. Jalur internet dan LoRa nanti cukup
//! menambah jenis baru di sini, tanpa mengubah suara, lokasi, atau catatan ukur.

use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Apa yang bisa dibawa satu jalur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Batas {
    /// Ukuran paket terbesar, dalam bita.
    pub ukuran: usize,
    /// Jeda antar kiriman. Nol untuk jalur cepat, yang membawa semuanya. Jalur lambat hanya membawa posisi terbaru.
    pub jeda: Duration,
}

pub trait Jalur: Send + Sync {
    fn batas(&self) -> Batas;
    /// Gagal kirim tidak dilaporkan, karena jalur nirkabel memang bisa hilang kapan saja.
    fn kirim(&self, paket: &[u8]);
    /// Menunggu sebentar, lalu `None` kalau tidak ada yang datang.
    fn terima(&self, wadah: &mut [u8]) -> Option<usize>;
}

/// Mengikat soket ke satu jaringan, supaya paketnya tidak lari ke kuota seluler.
#[uniffi::export(with_foreign)]
pub trait Pengikat: Send + Sync {
    fn ikat(&self, fd: i32);
}

pub fn ikat(soket: &UdpSocket, pengikat: &dyn Pengikat) {
    #[cfg(unix)]
    pengikat.ikat(std::os::fd::AsRawFd::as_raw_fd(soket));
    #[cfg(not(unix))]
    let _ = (soket, pengikat);
}

pub const TUNGGU: Duration = Duration::from_millis(200);
const LUPA_ALAMAT: Duration = Duration::from_secs(4);

pub fn buka_soket(port: u16) -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // Tanda "suara" (EF), supaya WiFi mendahulukan paket ini. Kalau ditolak sistem, tetap jalan.
    let _ = s.set_tos_v4(0xB8);
    let _ = s.set_send_buffer_size(64 * 1024);
    let _ = s.set_recv_buffer_size(256 * 1024);
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    s.set_read_timeout(Some(TUNGGU))?;
    Ok(s.into())
}

/// Jalur ke penghubung di HP pusat.
pub struct JalurUdp {
    soket: UdpSocket,
    sasaran: Vec<SocketAddr>,
    /// Alamat yang terakhir menjawab. Selama belum ada, semua sasaran dicoba.
    menjawab: Mutex<Option<(SocketAddr, Instant)>>,
}

impl JalurUdp {
    pub fn baru(sasaran: Vec<SocketAddr>, pengikat: Option<&dyn Pengikat>) -> io::Result<Self> {
        let soket = buka_soket(0)?;
        if let Some(p) = pengikat {
            ikat(&soket, p);
        }
        Ok(Self { soket, sasaran, menjawab: Mutex::new(None) })
    }
}

impl Jalur for JalurUdp {
    fn batas(&self) -> Batas {
        Batas { ukuran: 1400, jeda: Duration::ZERO }
    }

    fn kirim(&self, paket: &[u8]) {
        let satu = self.menjawab.lock().unwrap().filter(|(_, t)| t.elapsed() < LUPA_ALAMAT).map(|(a, _)| a);
        match satu {
            Some(a) => drop(self.soket.send_to(paket, a)),
            None => self.sasaran.iter().for_each(|a| drop(self.soket.send_to(paket, a))),
        }
    }

    fn terima(&self, wadah: &mut [u8]) -> Option<usize> {
        match self.soket.recv_from(wadah) {
            Ok((n, dari)) if self.sasaran.contains(&dari) => {
                *self.menjawab.lock().unwrap() = Some((dari, Instant::now()));
                Some(n)
            }
            Ok(_) => None,
            Err(e) => {
                // Selain habis waktu, kesalahan soket langsung kembali. Jeda ini mencegah putaran tanpa henti.
                if !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                None
            }
        }
    }
}
