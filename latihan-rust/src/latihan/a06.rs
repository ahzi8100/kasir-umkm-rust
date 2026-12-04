//! Latihan bab A6: error. Panduan: docs/panduan/A06-error.md
//!
//! Jalankan `cargo test a06`.

use thiserror::Error;

/// Kegagalan saat memproses pembayaran. Tipe ini sudah jadi; gunakan saja.
#[derive(Debug, Error, PartialEq)]
pub enum ErrorBayar {
    #[error("nominal \"{0}\" bukan angka yang valid")]
    BukanAngka(String),
    #[error("nominal tidak boleh negatif")]
    Negatif,
    #[error("uang kurang Rp{kurang}")]
    UangKurang { kurang: i64 },
}

/// Ubah teks isian menjadi nominal. Spasi di depan dan belakang diabaikan.
///
/// - Bukan angka → `Err(ErrorBayar::BukanAngka(<teks yang sudah di-trim>))`
/// - Angka negatif → `Err(ErrorBayar::Negatif)`
///
/// Petunjuk: `teks.trim().parse::<i64>()` menghasilkan `Result`; ubah error-nya
/// dengan `map_err`.
pub fn parse_nominal(teks: &str) -> Result<i64, ErrorBayar> {
    todo!()
}

/// Kembalian = dibayar − total. Jika uangnya kurang, kembalikan
/// `Err(ErrorBayar::UangKurang { kurang })`.
pub fn kembalian(total: i64, dibayar: i64) -> Result<i64, ErrorBayar> {
    todo!()
}

/// Gabungkan keduanya: baca `teks_dibayar`, lalu hitung kembalian.
///
/// Petunjuk: dengan operator `?` fungsi ini cukup dua baris.
pub fn bayar(total: i64, teks_dibayar: &str) -> Result<i64, ErrorBayar> {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a06::*;

    #[test]
    fn parse_nominal_berhasil_dan_gagal() {
        assert_eq!(parse_nominal(" 5000 "), Ok(5_000));
        assert_eq!(parse_nominal("0"), Ok(0));
        assert_eq!(
            parse_nominal(" lima ribu "),
            Err(ErrorBayar::BukanAngka("lima ribu".to_string()))
        );
        assert_eq!(parse_nominal("-1"), Err(ErrorBayar::Negatif));
    }

    #[test]
    fn kembalian_atau_uang_kurang() {
        assert_eq!(kembalian(15_000, 20_000), Ok(5_000));
        assert_eq!(kembalian(15_000, 15_000), Ok(0));
        assert_eq!(
            kembalian(15_000, 10_000),
            Err(ErrorBayar::UangKurang { kurang: 5_000 })
        );
    }

    #[test]
    fn bayar_meneruskan_error_dengan_tanda_tanya() {
        assert_eq!(bayar(15_000, "20000"), Ok(5_000));
        assert_eq!(
            bayar(15_000, "abc"),
            Err(ErrorBayar::BukanAngka("abc".to_string()))
        );
        assert_eq!(
            bayar(15_000, "1000"),
            Err(ErrorBayar::UangKurang { kurang: 14_000 })
        );
    }

    #[test]
    fn pesan_error_dari_thiserror() {
        let error = ErrorBayar::UangKurang { kurang: 500 };
        assert_eq!(error.to_string(), "uang kurang Rp500");
    }
}
