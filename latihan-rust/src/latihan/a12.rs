//! Latihan bab A12: tes. Panduan: docs/panduan/A12-tes.md
//!
//! Jalankan `cargo test a12`. Setelah lulus, tambahkan kasus Anda sendiri ke
//! tabel di tes `validasi_username_berbasis_tabel`.

/// Nomor transaksi "TRX-<tanggal>-<id enam digit>".
/// Contoh: (42, "20261204") menjadi "TRX-20261204-000042".
///
/// Petunjuk: `{id:06}` di `format!` menambah nol di depan sampai enam digit.
pub fn nomor_transaksi(id: u64, tanggal: &str) -> String {
    todo!()
}

/// Validasi username seperti di aplikasi kasir: 3–32 karakter, hanya huruf
/// kecil `a`–`z`, angka `0`–`9`, garis bawah `_`, dan titik `.`.
///
/// Kembalikan `Ok(())` jika valid, atau `Err(pesan)` dengan pesan bebas.
pub fn validasi_username(username: &str) -> Result<(), String> {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a12::*;

    #[test]
    fn nomor_transaksi_enam_digit() {
        assert_eq!(nomor_transaksi(42, "20261204"), "TRX-20261204-000042");
        assert_eq!(
            nomor_transaksi(1_234_567, "20261204"),
            "TRX-20261204-1234567"
        );
    }

    /// Tes berbasis tabel: satu daftar kasus, satu perulangan.
    #[test]
    fn validasi_username_berbasis_tabel() {
        let kasus = [
            ("kasir1", true),
            ("siti.aminah", true),
            ("pemilik_toko", true),
            ("abc", true),
            ("ab", false),
            ("Kasir1", false),
            ("kasir 1", false),
            ("kasir-1", false),
            ("", false),
            ("a234567890123456789012345678901b", true),
            ("a234567890123456789012345678901bc", false),
        ];
        for (username, valid) in kasus {
            assert_eq!(
                validasi_username(username).is_ok(),
                valid,
                "username {username:?}"
            );
        }
    }
}
