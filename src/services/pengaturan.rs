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
