//! Transaksi penjualan, itemnya, serta enum metode bayar dan status.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::NilaiTidakDikenal;

/// Cara pelanggan membayar. Disimpan sebagai `TEXT` di `transaksi.metode_bayar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetodeBayar {
    Tunai,
    Qris,
    Transfer,
    Debit,
}

impl MetodeBayar {
    /// Semua varian, untuk pilihan di layar kasir dan filter laporan.
    pub const SEMUA: [MetodeBayar; 4] = [
        MetodeBayar::Tunai,
        MetodeBayar::Qris,
        MetodeBayar::Transfer,
        MetodeBayar::Debit,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            MetodeBayar::Tunai => "tunai",
            MetodeBayar::Qris => "qris",
            MetodeBayar::Transfer => "transfer",
            MetodeBayar::Debit => "debit",
        }
    }
}

impl fmt::Display for MetodeBayar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            MetodeBayar::Tunai => "Tunai",
            MetodeBayar::Qris => "QRIS",
            MetodeBayar::Transfer => "Transfer",
            MetodeBayar::Debit => "Debit",
        };
        f.write_str(label)
    }
}

impl FromStr for MetodeBayar {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        MetodeBayar::SEMUA
            .into_iter()
            .find(|metode| metode.as_str() == teks)
            .ok_or_else(|| NilaiTidakDikenal(teks.to_string()))
    }
}

impl TryFrom<String> for MetodeBayar {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Status transaksi. Transaksi tidak pernah dihapus; pembatalan mengubah status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTransaksi {
    Selesai,
    Batal,
}

impl StatusTransaksi {
    pub const SEMUA: [StatusTransaksi; 2] = [StatusTransaksi::Selesai, StatusTransaksi::Batal];

    pub fn as_str(&self) -> &'static str {
        match self {
            StatusTransaksi::Selesai => "selesai",
            StatusTransaksi::Batal => "batal",
        }
    }
}

impl fmt::Display for StatusTransaksi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            StatusTransaksi::Selesai => "Selesai",
            StatusTransaksi::Batal => "Dibatalkan",
        };
        f.write_str(label)
    }
}

impl FromStr for StatusTransaksi {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        StatusTransaksi::SEMUA
            .into_iter()
            .find(|status| status.as_str() == teks)
            .ok_or_else(|| NilaiTidakDikenal(teks.to_string()))
    }
}

impl TryFrom<String> for StatusTransaksi {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Satu transaksi penjualan, lengkap dengan nama kasir dan pembatalnya.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Transaksi {
    pub id: i64,
    pub nomor: String,
    pub kasir_id: i64,
    pub nama_kasir: String,
    pub subtotal: i64,
    pub diskon: i64,
    pub total: i64,
    #[sqlx(try_from = "String")]
    pub metode_bayar: MetodeBayar,
    pub dibayar: i64,
    pub kembalian: i64,
    #[sqlx(try_from = "String")]
    pub status: StatusTransaksi,
    pub alasan_batal: Option<String>,
    pub dibatalkan_oleh: Option<i64>,
    pub nama_pembatal: Option<String>,
    pub dibatalkan_pada: Option<DateTime<Utc>>,
    pub dibuat_pada: DateTime<Utc>,
}

impl Transaksi {
    pub fn batal(&self) -> bool {
        self.status == StatusTransaksi::Batal
    }

    pub fn tunai(&self) -> bool {
        self.metode_bayar == MetodeBayar::Tunai
    }
}

/// Satu baris barang dalam transaksi. Nama dan harga adalah salinan saat
/// transaksi dibuat, jadi tidak berubah walaupun produknya diubah kemudian.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TransaksiItem {
    pub id: i64,
    pub transaksi_id: i64,
    pub produk_id: i64,
    pub nama_produk: String,
    pub harga_satuan: i64,
    pub harga_beli_satuan: i64,
    pub jumlah: i32,
    pub subtotal: i64,
}

/// Format nomor transaksi: `TRX-YYYYMMDD-NNNNNN`, dengan tanggal di zona toko
/// dan id transaksi minimal 6 digit.
pub fn format_nomor(id: i64, tanggal: chrono::NaiveDate) -> String {
    format!("TRX-{}-{id:06}", tanggal.format("%Y%m%d"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn enum_bolak_balik_dari_teks() {
        for metode in MetodeBayar::SEMUA {
            assert_eq!(metode.as_str().parse::<MetodeBayar>().unwrap(), metode);
        }
        for status in StatusTransaksi::SEMUA {
            assert_eq!(status.as_str().parse::<StatusTransaksi>().unwrap(), status);
        }
        assert!("kartu".parse::<MetodeBayar>().is_err());
        assert_eq!(MetodeBayar::Qris.to_string(), "QRIS");
    }

    #[test]
    fn nomor_transaksi_enam_digit() {
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        assert_eq!(format_nomor(123, tanggal), "TRX-20261204-000123");
        assert_eq!(format_nomor(1_234_567, tanggal), "TRX-20261204-1234567");
    }
}
