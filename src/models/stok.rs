//! Jenis mutasi stok dan riwayatnya.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::NilaiTidakDikenal;

/// Penyebab perubahan stok. Disimpan sebagai `TEXT` di kolom `mutasi_stok.jenis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JenisMutasi {
    StokAwal,
    Masuk,
    Penyesuaian,
    Penjualan,
    Pembatalan,
}

impl JenisMutasi {
    /// Semua varian, untuk pilihan filter di halaman riwayat.
    pub const SEMUA: [JenisMutasi; 5] = [
        JenisMutasi::StokAwal,
        JenisMutasi::Masuk,
        JenisMutasi::Penyesuaian,
        JenisMutasi::Penjualan,
        JenisMutasi::Pembatalan,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            JenisMutasi::StokAwal => "stok_awal",
            JenisMutasi::Masuk => "masuk",
            JenisMutasi::Penyesuaian => "penyesuaian",
            JenisMutasi::Penjualan => "penjualan",
            JenisMutasi::Pembatalan => "pembatalan",
        }
    }
}

impl fmt::Display for JenisMutasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            JenisMutasi::StokAwal => "Stok awal",
            JenisMutasi::Masuk => "Barang masuk",
            JenisMutasi::Penyesuaian => "Penyesuaian",
            JenisMutasi::Penjualan => "Penjualan",
            JenisMutasi::Pembatalan => "Pembatalan",
        };
        f.write_str(label)
    }
}

impl FromStr for JenisMutasi {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        JenisMutasi::SEMUA
            .into_iter()
            .find(|jenis| jenis.as_str() == teks)
            .ok_or_else(|| NilaiTidakDikenal(teks.to_string()))
    }
}

impl TryFrom<String> for JenisMutasi {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Satu baris riwayat mutasi, lengkap dengan nama produk dan pengguna.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MutasiStok {
    pub id: i64,
    pub produk_id: i64,
    pub nama_produk: String,
    #[sqlx(try_from = "String")]
    pub jenis: JenisMutasi,
    pub jumlah: i32,
    pub stok_setelah: i32,
    pub transaksi_id: Option<i64>,
    pub nama_pengguna: String,
    pub catatan: String,
    pub dibuat_pada: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jenis_mutasi_bolak_balik_dari_teks() {
        for jenis in JenisMutasi::SEMUA {
            assert_eq!(jenis.as_str().parse::<JenisMutasi>().unwrap(), jenis);
        }
        assert!("hilang".parse::<JenisMutasi>().is_err());
    }
}
