//! Data kategori dan produk.

use chrono::{DateTime, Utc};

/// Kategori produk beserta jumlah produk di dalamnya.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Kategori {
    pub id: i64,
    pub nama: String,
    pub jumlah_produk: i64,
}

/// Produk di katalog, lengkap dengan nama kategorinya (hasil `LEFT JOIN`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Produk {
    pub id: i64,
    pub kategori_id: Option<i64>,
    /// `None` jika produk tidak punya kategori.
    pub nama_kategori: Option<String>,
    pub barcode: Option<String>,
    pub nama: String,
    pub satuan: String,
    pub harga_jual: i64,
    pub harga_beli: i64,
    pub stok: i32,
    pub stok_minimum: i32,
    pub aktif: bool,
    pub dibuat_pada: DateTime<Utc>,
    pub diperbarui_pada: DateTime<Utc>,
}

impl Produk {
    /// Stok sama dengan atau di bawah stok minimum.
    pub fn menipis(&self) -> bool {
        self.stok <= self.stok_minimum
    }

    /// Selisih stok terhadap stok minimum (0 jika stok sudah cukup).
    pub fn kekurangan(&self) -> i32 {
        (self.stok_minimum - self.stok).max(0)
    }

    /// Nama kategori untuk ditampilkan.
    pub fn label_kategori(&self) -> &str {
        self.nama_kategori.as_deref().unwrap_or("Tanpa kategori")
    }
}
