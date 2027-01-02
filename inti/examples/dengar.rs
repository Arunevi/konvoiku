//! Mendengarkan hasil suara setelah lewat jaringan buruk, untuk dinilai dengan telinga atau alat ukur.
//! Pakai: dengar <masuk.raw> <keluar.raw> <paket hilang per seribu> <panjang gerombolan>
//! Berkasnya 16 kHz, 16 bit, satu saluran.

use konvoiku_inti::suara::{Pengode, Penyangga, SAMPEL};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (hilang, gerombol): (u32, u32) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let pcm: Vec<i16> = std::fs::read(&a[1]).unwrap().as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let (mut kode, mut buka, mut acak, mut sisa) = (Pengode::baru(), Penyangga::default(), 1u32, 0u32);
    let mut keluar = vec![];
    for (i, p) in pcm.as_chunks::<SAMPEL>().0.iter().enumerate() {
        let d = kode.kode(p);
        acak = acak.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        if sisa == 0 && (acak >> 16) % 1000 < hilang / gerombol.max(1) {
            sisa = gerombol;
        }
        if sisa > 0 {
            sisa -= 1;
        } else {
            buka.masuk(i as u32, d);
        }
        let mut k = [0; SAMPEL];
        if !buka.ambil(&mut k) {
            k.fill(0);
        }
        keluar.extend(k.iter().flat_map(|s| s.to_le_bytes()));
    }
    std::fs::write(&a[2], keluar).unwrap();
    println!("{:?}, penyangga {} ms", buka.hitungan, buka.kedalaman_ms());
}
