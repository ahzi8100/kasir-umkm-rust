//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod pengaturan;

/// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(db).await?;
    Ok(())
}
