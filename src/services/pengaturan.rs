//! Membaca dan mengubah pengaturan toko.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;

/// Mengambil satu-satunya baris pengaturan toko.
pub async fn ambil(db: &PgPool) -> Result<PengaturanToko, AppError> {
    let pengaturan = sqlx::query_as::<_, PengaturanToko>(
        "SELECT nama_toko, alamat, telepon, catatan_struk, lebar_struk_mm, diperbarui_pada
         FROM pengaturan_toko WHERE id = 1",
    )
    .fetch_one(db)
    .await?;
    Ok(pengaturan)
}

/// Data pengaturan yang sudah divalidasi.
#[derive(Debug, Clone)]
pub struct DataPengaturan {
    pub nama_toko: String,
    pub alamat: String,
    pub telepon: String,
    pub catatan_struk: String,
    pub lebar_struk_mm: i16,
}

/// Menyimpan pengaturan toko.
pub async fn simpan(db: &PgPool, data: &DataPengaturan) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE pengaturan_toko
         SET nama_toko = $1, alamat = $2, telepon = $3, catatan_struk = $4,
             lebar_struk_mm = $5, diperbarui_pada = now()
         WHERE id = 1",
    )
    .bind(&data.nama_toko)
    .bind(&data.alamat)
    .bind(&data.telepon)
    .bind(&data.catatan_struk)
    .bind(data.lebar_struk_mm)
    .execute(db)
    .await?;
    Ok(())
}
