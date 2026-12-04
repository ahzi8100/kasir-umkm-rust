//! Latihan Rust untuk panduan belajar Kasir UMKM.
//!
//! - `src/latihan/aNN.rs`: latihan bab ANN. Ganti setiap `todo!()` dengan kode
//!   yang benar, lalu jalankan `cargo test aNN` (misalnya `cargo test a04`).
//! - `src/solusi/aNN.rs`: jawabannya. Coba sendiri dulu sebelum membuka.
//! - `examples/`: contoh kode dari setiap bab; jalankan dengan
//!   `cargo run --example a02_tipe`.
//!
//! `cargo test --features solusi` menjalankan tes yang sama terhadap jawaban.

pub mod latihan;

#[cfg(feature = "solusi")]
pub mod solusi;
