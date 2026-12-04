//! Katalog produk dan kategori: cari, tambah, ubah, aktif/nonaktif.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::produk::{Kategori, Produk};
use crate::models::stok::JenisMutasi;
use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};
use crate::services::{adalah_pelanggaran_fk, adalah_pelanggaran_unik, stok};

/// Pilihan filter kategori di daftar produk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKategori {
    Semua,
    TanpaKategori,
    Id(i64),
}

/// Pilihan filter status di daftar produk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterStatus {
    Aktif,
    Nonaktif,
    Semua,
}

/// Kriteria pencarian produk.
#[derive(Debug, Clone)]
pub struct FilterProduk {
    /// Kata kunci untuk nama atau barcode; kosong berarti semua.
    pub kata: String,
    pub kategori: FilterKategori,
    pub status: FilterStatus,
}

/// Data produk yang sudah divalidasi, untuk tambah dan ubah.
#[derive(Debug, Clone)]
pub struct DataProduk {
    pub kategori_id: Option<i64>,
    pub barcode: Option<String>,
    pub nama: String,
    pub satuan: String,
    pub harga_jual: i64,
    pub harga_beli: i64,
    pub stok_minimum: i32,
}

/// Mengubah kata kunci menjadi pola `ILIKE '%kata%'`.
///
/// Karakter `%`, `_`, dan `\` punya arti khusus di `ILIKE`, jadi di-*escape*
/// agar dicari apa adanya. Nilai ini tetap dikirim sebagai parameter bind,
/// bukan dirangkai ke dalam teks SQL.
pub fn pola_ilike(kata: &str) -> String {
    let aman = kata
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{aman}%")
}

/// Barcode dipangkas spasinya; barcode kosong disimpan sebagai `NULL`.
pub fn normalisasi_barcode(barcode: Option<&str>) -> Option<String> {
    barcode
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(str::to_string)
}

/// Menerjemahkan pelanggaran constraint menjadi pesan ramah.
fn terjemahkan_error(error: sqlx::Error) -> AppError {
    if adalah_pelanggaran_unik(&error) {
        AppError::Konflik("Barcode sudah dipakai produk lain".to_string())
    } else if adalah_pelanggaran_fk(&error) {
        AppError::Validasi("Kategori tidak ditemukan".to_string())
    } else {
        AppError::Database(error)
    }
}

/// Mencari produk menurut filter, 50 baris per halaman, urut nama.
pub async fn cari(
    db: &PgPool,
    filter: &FilterProduk,
    hal: i64,
) -> Result<Halaman<Produk>, AppError> {
    // Filter opsional ditulis dengan pola `($1 IS NULL OR ...)`, sehingga SQL-nya
    // tetap satu teks statis dan semua nilai dikirim lewat parameter bind.
    let pola = (!filter.kata.trim().is_empty()).then(|| pola_ilike(&filter.kata));
    let (kategori_id, tanpa_kategori) = match filter.kategori {
        FilterKategori::Semua => (None, false),
        FilterKategori::TanpaKategori => (None, true),
        FilterKategori::Id(id) => (Some(id), false),
    };
    let aktif = match filter.status {
        FilterStatus::Aktif => Some(true),
        FilterStatus::Nonaktif => Some(false),
        FilterStatus::Semua => None,
    };

    // `p.*` mengambil semua kolom produk; `nama_kategori` berasal dari JOIN.
    // `sqlx::FromRow` mencocokkan kolom dengan field struct menurut namanya.
    let baris = sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE ($1::text IS NULL OR p.nama ILIKE $1 OR p.barcode ILIKE $1)
           AND ($2::bigint IS NULL OR p.kategori_id = $2)
           AND (NOT $3 OR p.kategori_id IS NULL)
           AND ($4::boolean IS NULL OR p.aktif = $4)
         ORDER BY p.nama, p.id
         LIMIT $5 OFFSET $6",
    )
    .bind(pola)
    .bind(kategori_id)
    .bind(tanpa_kategori)
    .bind(aktif)
    .bind(BARIS_PER_HALAMAN + 1)
    .bind(offset_halaman(hal))
    .fetch_all(db)
    .await?;

    Ok(Halaman::dari_baris(baris, hal))
}

/// Pencarian untuk layar kasir: hanya produk aktif, maksimal 20 hasil.
pub async fn cari_untuk_kasir(db: &PgPool, kata: &str) -> Result<Vec<Produk>, AppError> {
    let daftar = sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE p.aktif AND (p.nama ILIKE $1 OR p.barcode ILIKE $1)
         ORDER BY p.nama, p.id
         LIMIT 20",
    )
    .bind(pola_ilike(kata))
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Id produk aktif yang barcode-nya sama persis dengan `barcode`.
pub async fn cari_barcode_aktif(db: &PgPool, barcode: &str) -> Result<Option<i64>, AppError> {
    let Some(barcode) = normalisasi_barcode(Some(barcode)) else {
        return Ok(None);
    };
    let id = sqlx::query_scalar("SELECT id FROM produk WHERE barcode = $1 AND aktif")
        .bind(barcode)
        .fetch_optional(db)
        .await?;
    Ok(id)
}

/// Mengambil satu produk menurut id, termasuk yang nonaktif.
pub async fn ambil(db: &PgPool, id: i64) -> Result<Produk, AppError> {
    sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE p.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::TidakDitemukan)
}

/// Menambah produk. Stok awal lebih dari 0 dicatat sebagai mutasi `stok_awal`.
pub async fn buat(
    db: &PgPool,
    data: &DataProduk,
    stok_awal: i32,
    pengguna_id: i64,
) -> Result<i64, AppError> {
    let mut tx = db.begin().await?;

    // Produk dibuat dengan stok 0; stok awal masuk lewat `ubah_stok` agar
    // tercatat di mutasi seperti perubahan stok lainnya.
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO produk (kategori_id, barcode, nama, satuan, harga_jual, harga_beli, stok_minimum)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(data.kategori_id)
    .bind(normalisasi_barcode(data.barcode.as_deref()))
    .bind(&data.nama)
    .bind(&data.satuan)
    .bind(data.harga_jual)
    .bind(data.harga_beli)
    .bind(data.stok_minimum)
    .fetch_one(&mut *tx)
    .await
    .map_err(terjemahkan_error)?;

    if stok_awal > 0 {
        stok::ubah_stok(
            &mut tx,
            id,
            stok_awal,
            JenisMutasi::StokAwal,
            None,
            pengguna_id,
            "Stok awal",
        )
        .await?;
    }

    tx.commit().await?;
    Ok(id)
}

/// Mengubah data produk. Stok sengaja tidak ikut diubah (aturan 8.1).
pub async fn ubah(db: &PgPool, id: i64, data: &DataProduk) -> Result<(), AppError> {
    let hasil = sqlx::query(
        "UPDATE produk
         SET kategori_id = $1, barcode = $2, nama = $3, satuan = $4,
             harga_jual = $5, harga_beli = $6, stok_minimum = $7, diperbarui_pada = now()
         WHERE id = $8",
    )
    .bind(data.kategori_id)
    .bind(normalisasi_barcode(data.barcode.as_deref()))
    .bind(&data.nama)
    .bind(&data.satuan)
    .bind(data.harga_jual)
    .bind(data.harga_beli)
    .bind(data.stok_minimum)
    .bind(id)
    .execute(db)
    .await
    .map_err(terjemahkan_error)?;

    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    Ok(())
}

/// Mengaktifkan atau menonaktifkan produk. Produk tidak pernah dihapus permanen.
pub async fn atur_aktif(db: &PgPool, id: i64, aktif: bool) -> Result<Produk, AppError> {
    let hasil = sqlx::query("UPDATE produk SET aktif = $1, diperbarui_pada = now() WHERE id = $2")
        .bind(aktif)
        .bind(id)
        .execute(db)
        .await?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    ambil(db, id).await
}

// ---------------------------------------------------------------------------
// Kategori
// ---------------------------------------------------------------------------

/// Semua kategori urut nama, beserta jumlah produknya.
pub async fn daftar_kategori(db: &PgPool) -> Result<Vec<Kategori>, AppError> {
    let daftar = sqlx::query_as::<_, Kategori>(
        "SELECT k.id, k.nama, COUNT(p.id) AS jumlah_produk
         FROM kategori k
         LEFT JOIN produk p ON p.kategori_id = k.id
         GROUP BY k.id, k.nama
         ORDER BY k.nama",
    )
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

fn error_kategori(error: sqlx::Error) -> AppError {
    if adalah_pelanggaran_unik(&error) {
        AppError::Konflik("Kategori dengan nama itu sudah ada".to_string())
    } else {
        AppError::Database(error)
    }
}

pub async fn buat_kategori(db: &PgPool, nama: &str) -> Result<i64, AppError> {
    sqlx::query_scalar("INSERT INTO kategori (nama) VALUES ($1) RETURNING id")
        .bind(nama)
        .fetch_one(db)
        .await
        .map_err(error_kategori)
}

pub async fn ganti_nama_kategori(db: &PgPool, id: i64, nama: &str) -> Result<(), AppError> {
    let hasil = sqlx::query("UPDATE kategori SET nama = $1 WHERE id = $2")
        .bind(nama)
        .bind(id)
        .execute(db)
        .await
        .map_err(error_kategori)?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    Ok(())
}

/// Menghapus kategori. Produknya otomatis menjadi "Tanpa kategori" karena
/// foreign key `produk.kategori_id` memakai `ON DELETE SET NULL`.
pub async fn hapus_kategori(db: &PgPool, id: i64) -> Result<(), AppError> {
    let hasil = sqlx::query("DELETE FROM kategori WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pola_ilike_meng_escape_karakter_khusus() {
        assert_eq!(pola_ilike(" mi "), "%mi%");
        assert_eq!(pola_ilike("50%"), "%50\\%%");
        assert_eq!(pola_ilike("a_b"), "%a\\_b%");
    }

    #[test]
    fn barcode_kosong_menjadi_none() {
        assert_eq!(normalisasi_barcode(Some("  ")), None);
        assert_eq!(normalisasi_barcode(None), None);
        assert_eq!(
            normalisasi_barcode(Some(" 899123 ")),
            Some("899123".to_string())
        );
    }
}
