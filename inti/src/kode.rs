//! Kode QR untuk gabung: kunci rombongan, ditambah cara menemukan HP pusat.

use crate::sandi::PANJANG_RAHASIA;
use data_encoding::BASE64URL_NOPAD as B64;
use std::net::Ipv4Addr;

const AWALAN: &str = "konvoiku://gabung?";

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Undangan {
    pub rahasia: Vec<u8>,
    pub port: u16,
    /// Alamat HP pusat. Boleh kosong kalau ada hotspot, karena alamatnya sama dengan gerbang WiFi-nya.
    pub alamat: Vec<String>,
    /// Hotspot yang dinyalakan aplikasi. Kosong kalau kedua HP sudah ada di satu WiFi.
    pub wifi: Option<Wifi>,
    pub nama_pusat: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Wifi {
    pub nama: String,
    pub sandi: String,
}

#[derive(Debug, thiserror::Error, uniffi::Error, PartialEq)]
#[uniffi(flat_error)]
pub enum KodeSalah {
    #[error("Ini bukan kode QR Konvoiku.")]
    BukanKonvoiku,
    #[error("Kode ini dibuat versi Konvoiku yang lebih baru. Pasang versi yang sama di kedua HP.")]
    VersiBaru,
    #[error("Kode QR-nya tidak lengkap. Coba pindai lagi.")]
    TidakLengkap,
}

#[uniffi::export]
pub fn tulis_kode(u: Undangan) -> String {
    let t = |s: &str| B64.encode(s.as_bytes());
    let mut k = format!("{AWALAN}v=1&k={}&p={}&n={}", B64.encode(&u.rahasia), u.port, t(&u.nama_pusat));
    if !u.alamat.is_empty() {
        k += &format!("&a={}", u.alamat.join(","));
    }
    if let Some(w) = &u.wifi {
        k += &format!("&w={}&s={}", t(&w.nama), t(&w.sandi));
    }
    k
}

#[uniffi::export]
pub fn baca_kode(teks: String) -> Result<Undangan, KodeSalah> {
    let isi = teks.trim().strip_prefix(AWALAN).ok_or(KodeSalah::BukanKonvoiku)?;
    let ambil = |n: &str| isi.split('&').find_map(|b| b.split_once('=').filter(|(k, _)| *k == n).map(|(_, v)| v));
    let tulisan = |n: &str| -> Result<Option<String>, KodeSalah> {
        ambil(n)
            .map(|v| {
                B64.decode(v.as_bytes()).ok().and_then(|b| String::from_utf8(b).ok()).ok_or(KodeSalah::TidakLengkap)
            })
            .transpose()
    };
    match ambil("v") {
        Some("1") => {}
        Some(v) if v.parse::<u32>().is_ok() => return Err(KodeSalah::VersiBaru),
        _ => return Err(KodeSalah::TidakLengkap),
    }
    let rahasia = ambil("k").and_then(|k| B64.decode(k.as_bytes()).ok()).filter(|k| k.len() == PANJANG_RAHASIA);
    let alamat: Vec<String> = ambil("a").unwrap_or("").split(',').filter(|a| !a.is_empty()).map(String::from).collect();
    if alamat.iter().any(|a| a.parse::<Ipv4Addr>().is_err()) {
        return Err(KodeSalah::TidakLengkap);
    }
    let wifi = match (tulisan("w")?, tulisan("s")?) {
        (Some(nama), Some(sandi)) => Some(Wifi { nama, sandi }),
        (None, None) => None,
        _ => return Err(KodeSalah::TidakLengkap),
    };
    if wifi.is_none() && alamat.is_empty() {
        return Err(KodeSalah::TidakLengkap);
    }
    Ok(Undangan {
        rahasia: rahasia.ok_or(KodeSalah::TidakLengkap)?,
        port: ambil("p").and_then(|p| p.parse().ok()).filter(|p| *p > 0).ok_or(KodeSalah::TidakLengkap)?,
        alamat,
        wifi,
        nama_pusat: tulisan("n")?.unwrap_or_default(),
    })
}

#[uniffi::export]
pub fn rahasia_baru() -> Vec<u8> {
    crate::sandi::acak::<PANJANG_RAHASIA>().to_vec()
}

#[cfg(test)]
mod uji {
    use super::*;

    fn contoh() -> Undangan {
        Undangan {
            rahasia: (0..16).collect(),
            port: 47770,
            alamat: vec!["192.168.43.1".into()],
            wifi: Some(Wifi { nama: "AndroidShare & \"teman\" é".into(), sandi: "a=b&c,d%".into() }),
            nama_pusat: "Budi 🏍".into(),
        }
    }

    #[test]
    fn bolak_balik() {
        let u = contoh();
        assert_eq!(baca_kode(tulis_kode(u.clone())), Ok(u));
        let tanpa = Undangan { wifi: None, ..contoh() };
        assert_eq!(baca_kode(format!("  {}\n", tulis_kode(tanpa.clone()))), Ok(tanpa));
    }

    #[test]
    fn kode_lain_ditolak_dengan_alasan() {
        assert_eq!(baca_kode("WIFI:S:rumah;T:WPA;P:rahasia;;".into()), Err(KodeSalah::BukanKonvoiku));
        let k = tulis_kode(contoh());
        assert_eq!(baca_kode(k.replace("v=1", "v=2")), Err(KodeSalah::VersiBaru));
        assert_eq!(baca_kode(k.replace("192.168.43.1", "contoh.com")), Err(KodeSalah::TidakLengkap));
        for i in AWALAN.len()..k.len() {
            let _ = baca_kode(k.chars().take(i).collect());
        }
        assert_eq!(baca_kode(k.split("&p=").next().unwrap().into()), Err(KodeSalah::TidakLengkap));
    }
}
