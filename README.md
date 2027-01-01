# Konvoiku

Aplikasi Android untuk berbagi lokasi dan ngobrol saat touring, lewat hotspot salah satu HP dan tanpa internet.

Yang ada sekarang baru **versi uji untuk dua HP**. Tugasnya menjawab satu pertanyaan: sampai jarak berapa suara dan lokasi masih bagus lewat hotspot HP, saat motornya jalan.

## Yang sudah bisa

- Gabung dengan memindai kode QR. Hotspotnya dinyalakan aplikasi sendiri.
- Ngobrol langsung lewat mikrofon HP, earphone kabel, atau Bluetooth, juga saat layar mati.
- Jarak, arah, dan umur posisi teman di radar.
- Catatan jarak dibanding suara yang hilang, jeda, dan saat putus. Bisa dibagikan, tanpa koordinat.

Belum ada peta, jalur internet, dan LoRa.

## Isi repo

| Folder | Isi |
| --- | --- |
| `inti/` | Rust: kode QR, kunci rombongan, penerus paket, suara (Opus), lokasi, dan catatan ukur. Tidak bergantung pada Android. |
| `android/` | Kotlin: layar, hotspot, mikrofon, GPS, dan layanan latar. |
| `alat/` | Skrip membangun dan menguji. |
| `docs/tes-jalan.md` | Cara tes dengan dua HP sungguhan. |

Setiap jalur pengantar paket memenuhi sifat `Jalur` di `inti/src/jalur.rs`, yang menyebutkan ukuran dan jeda kirimannya. Internet atau LoRa nanti masuk sebagai jalur tambahan.

## Privasi

Suara dan posisi dikunci di HP pengirim dengan kunci dari kode QR (ChaCha20-Poly1305), dan baru dibuka di HP teman. Tidak ada server. Siapa pun yang memindai kode QR bisa ikut mendengar, jadi jangan bagikan fotonya.

## Membangun

Butuh Rust, CMake, JDK 21, dan Android SDK dengan NDK.

```bash
cargo test --release                      # inti
cd android && ./gradlew :app:assembleRelease   # APK
```

Rilis dibuat workflow **Rilis** dari `main`. Kuncinya ada di GitHub Secrets, dibuat sekali dengan `alat/buat_kunci.sh`. Untuk versi baru, naikkan `versionName` di `android/app/build.gradle.kts` dan tulis `alat/catatan-rilis/<versi>.md`.

`alat/uji_berdua.sh` dan `alat/uji_hotspot.sh` memasang APK di dua emulator lalu menjalankan perjalanan penuh dengan jaringan yang sengaja diganggu, hotspot, dan suara. GitHub Actions menjalankannya di setiap perubahan.
