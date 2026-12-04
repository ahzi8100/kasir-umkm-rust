//! Skrip build: minta Cargo mengompilasi ulang jika folder `migrations/` berubah.
//!
//! Makro `sqlx::migrate!()` menanam file migrasi ke dalam binary saat kompilasi.
//! Tanpa baris di bawah, menambah file migrasi baru tanpa mengubah kode Rust
//! tidak memicu kompilasi ulang, sehingga migrasi baru tidak ikut terpasang.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
