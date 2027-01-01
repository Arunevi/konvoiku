//! Inti Konvoiku, dipakai aplikasi Android lewat UniFFI.

pub mod jalur;
pub mod kode;
pub mod lokasi;
pub mod mesin;
pub mod paket;
pub mod penghubung;
pub mod sandi;
pub mod suara;
pub mod ukur;

uniffi::setup_scaffolding!();
