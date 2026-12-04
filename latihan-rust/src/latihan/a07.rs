//! Latihan bab A7: koleksi dan iterator. Panduan: docs/panduan/A07-koleksi-dan-iterator.md
//!
//! Jalankan `cargo test a07`.

use std::collections::HashMap;

/// Total keranjang. Setiap item berupa tuple `(harga, jumlah)`.
///
/// Kerjakan dengan iterator: `item.iter().map(...).sum()`, tanpa `for`.
pub fn total_keranjang(item: &[(i64, i64)]) -> i64 {
    todo!()
}

/// Nama produk yang stoknya sama dengan atau di bawah `batas`, berurutan
/// seperti di daftar.
///
/// Kerjakan dengan `filter`, `map`, dan `collect`.
pub fn stok_menipis(produk: &[(String, i32)], batas: i32) -> Vec<String> {
    todo!()
}

/// Hitung berapa kali setiap metode bayar muncul.
///
/// Petunjuk: `*hitungan.entry(m.to_string()).or_insert(0) += 1;`
pub fn hitung_metode(metode: &[&str]) -> HashMap<String, usize> {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a07::*;

    #[test]
    fn total_dengan_map_dan_sum() {
        assert_eq!(total_keranjang(&[(3_500, 2), (4_000, 1)]), 11_000);
        assert_eq!(total_keranjang(&[]), 0);
    }

    #[test]
    fn stok_menipis_dengan_filter() {
        let produk = vec![
            ("Teh".to_string(), 12),
            ("Gula".to_string(), 2),
            ("Kopi".to_string(), 5),
        ];
        assert_eq!(stok_menipis(&produk, 5), vec!["Gula", "Kopi"]);
        assert!(stok_menipis(&produk, 1).is_empty());
    }

    #[test]
    fn hitung_dengan_hashmap() {
        let hasil = hitung_metode(&["tunai", "qris", "tunai", "debit", "tunai"]);
        assert_eq!(hasil.get("tunai"), Some(&3));
        assert_eq!(hasil.get("qris"), Some(&1));
        assert_eq!(hasil.get("transfer"), None);
        assert_eq!(hasil.len(), 3);
    }
}
