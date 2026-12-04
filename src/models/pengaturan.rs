//! Data pengaturan toko (tabel `pengaturan_toko`).

use chrono::{DateTime, Utc};

/// Identitas toko dan pengaturan struk. Hanya ada satu baris di database.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PengaturanToko {
    pub nama_toko: String,
    pub alamat: String,
    pub telepon: String,
    pub catatan_struk: String,
    pub lebar_struk_mm: i16,
    pub diperbarui_pada: DateTime<Utc>,
}
