//! Latihan bab A3: fungsi dan alur. Panduan: docs/panduan/A03-fungsi-dan-alur.md
//!
//! Jalankan `cargo test a03`.

/// Status stok sebuah produk:
///
/// - `"habis"` jika stok 0 atau kurang,
/// - `"menipis"` jika stok sama dengan atau di bawah `minimum`,
/// - `"aman"` selain itu.
pub fn status_stok(stok: i32, minimum: i32) -> &'static str {
    todo!()
}

/// Jumlah 1 + 2 + ... + n. Kerjakan dengan perulangan `for` dan range `1..=n`.
pub fn jumlah_sampai(n: u32) -> u32 {
    todo!()
}

/// Nama metode bayar dari kodenya, dengan `match`:
/// 1 → "Tunai", 2 → "QRIS", 3 → "Transfer", 4 → "Debit", lainnya → "Tidak dikenal".
pub fn nama_metode(kode: u8) -> &'static str {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a03::*;

    #[test]
    fn status_stok_tiga_kemungkinan() {
        assert_eq!(status_stok(0, 5), "habis");
        assert_eq!(status_stok(-2, 5), "habis");
        assert_eq!(status_stok(5, 5), "menipis");
        assert_eq!(status_stok(3, 5), "menipis");
        assert_eq!(status_stok(6, 5), "aman");
    }

    #[test]
    fn jumlah_berurutan() {
        assert_eq!(jumlah_sampai(0), 0);
        assert_eq!(jumlah_sampai(1), 1);
        assert_eq!(jumlah_sampai(10), 55);
    }

    #[test]
    fn nama_metode_dari_kode() {
        assert_eq!(nama_metode(1), "Tunai");
        assert_eq!(nama_metode(2), "QRIS");
        assert_eq!(nama_metode(3), "Transfer");
        assert_eq!(nama_metode(4), "Debit");
        assert_eq!(nama_metode(0), "Tidak dikenal");
        assert_eq!(nama_metode(9), "Tidak dikenal");
    }
}
