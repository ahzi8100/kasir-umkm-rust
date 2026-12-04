//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod auth;
pub mod batas_login;
pub mod keranjang;
pub mod laporan;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;
pub mod transaksi;

/// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(db).await?;
    Ok(())
}

/// `true` jika error berasal dari pelanggaran constraint `UNIQUE`.
///
/// Validasi di Rust adalah lapisan utama; constraint database adalah pengaman
/// terakhir. Pelanggaran `UNIQUE` diterjemahkan menjadi pesan ramah oleh
/// service yang memanggil fungsi ini.
pub fn adalah_pelanggaran_unik(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|e| e.is_unique_violation())
}

/// `true` jika error berasal dari pelanggaran foreign key, misalnya kategori
/// yang dipilih ternyata sudah dihapus.
pub fn adalah_pelanggaran_fk(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|e| e.is_foreign_key_violation())
}
