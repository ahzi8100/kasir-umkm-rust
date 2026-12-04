//! Struct hasil laporan penjualan dan periode laporan.

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;

use super::transaksi::MetodeBayar;
use crate::util::waktu;

/// Rentang laporan terpanjang, dalam hari.
pub const MAKS_HARI_LAPORAN: i64 = 366;

/// Periode laporan dalam tanggal lokal toko, `dari` dan `sampai` sama-sama ikut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Periode {
    pub dari: NaiveDate,
    pub sampai: NaiveDate,
}

impl Periode {
    /// Membuat periode yang sah: `dari` tidak setelah `sampai`, paling lama 366 hari.
    pub fn baru(dari: NaiveDate, sampai: NaiveDate) -> Result<Periode, String> {
        if dari > sampai {
            return Err("Tanggal awal tidak boleh setelah tanggal akhir".to_string());
        }
        let periode = Periode { dari, sampai };
        if periode.jumlah_hari() > MAKS_HARI_LAPORAN {
            return Err(format!(
                "Rentang laporan paling lama {MAKS_HARI_LAPORAN} hari"
            ));
        }
        Ok(periode)
    }

    /// Periode satu hari.
    pub fn satu_hari(tanggal: NaiveDate) -> Periode {
        Periode {
            dari: tanggal,
            sampai: tanggal,
        }
    }

    /// `jumlah` hari terakhir sampai dengan `tanggal` (ikut dihitung).
    pub fn hari_terakhir(tanggal: NaiveDate, jumlah: i64) -> Periode {
        Periode {
            dari: tanggal - TimeDelta::days(jumlah - 1),
            sampai: tanggal,
        }
    }

    pub fn jumlah_hari(&self) -> i64 {
        (self.sampai - self.dari).num_days() + 1
    }

    /// Batas UTC untuk SQL: `dibuat_pada >= awal AND dibuat_pada < akhir`.
    pub fn batas_utc(&self, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
        waktu::rentang_utc(self.dari, self.sampai, zona)
    }

    /// Setiap tanggal di periode ini, berurutan.
    pub fn semua_tanggal(&self) -> impl Iterator<Item = NaiveDate> {
        self.dari.iter_days().take(self.jumlah_hari() as usize)
    }
}

/// Angka utama penjualan: dipakai kartu dasbor dan laporan periode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RingkasanPenjualan {
    pub omzet: i64,
    pub jumlah_transaksi: i64,
    pub rata_rata: i64,
    pub laba_kotor: i64,
}

/// Penjualan satu hari (tanggal lokal toko).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenjualanHarian {
    pub tanggal: NaiveDate,
    pub omzet: i64,
    pub jumlah_transaksi: i64,
    pub laba_kotor: i64,
}

/// Produk menurut jumlah terjual dalam periode.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ProdukTerlaris {
    pub produk_id: i64,
    pub nama: String,
    pub jumlah: i64,
    /// Σ subtotal item (sebelum diskon transaksi).
    pub nilai: i64,
}

/// Nilai penjualan satu kategori (kategori produk saat ini).
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PenjualanKategori {
    pub nama_kategori: String,
    pub nilai: i64,
}

/// Rincian per kategori. Diskon dicatat terpisah agar
/// Σ nilai kategori − diskon sama dengan omzet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RincianKategori {
    pub baris: Vec<PenjualanKategori>,
    pub diskon: i64,
    pub total: i64,
}

/// Penjualan per metode bayar.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PenjualanMetode {
    #[sqlx(try_from = "String")]
    pub metode_bayar: MetodeBayar,
    pub jumlah_transaksi: i64,
    pub nilai: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tanggal(t: &str) -> NaiveDate {
        waktu::parse_tanggal(t).unwrap()
    }

    #[test]
    fn periode_divalidasi() {
        assert!(Periode::baru(tanggal("2026-12-05"), tanggal("2026-12-04")).is_err());
        let setahun = Periode::baru(tanggal("2026-01-01"), tanggal("2026-12-31")).unwrap();
        assert_eq!(setahun.jumlah_hari(), 365);
        // 2028 adalah tahun kabisat: 366 hari masih boleh, 367 tidak.
        assert!(Periode::baru(tanggal("2028-01-01"), tanggal("2028-12-31")).is_ok());
        assert!(Periode::baru(tanggal("2026-01-01"), tanggal("2027-01-02")).is_err());
    }

    #[test]
    fn tujuh_hari_terakhir() {
        let p = Periode::hari_terakhir(tanggal("2026-12-04"), 7);
        assert_eq!(p.dari, tanggal("2026-11-28"));
        let semua: Vec<NaiveDate> = p.semua_tanggal().collect();
        assert_eq!(semua.len(), 7);
        assert_eq!(semua[6], tanggal("2026-12-04"));
    }
}
