//! Latihan bab A2: variabel dan tipe. Panduan: docs/panduan/A02-variabel-dan-tipe.md
//!
//! Jalankan `cargo test a02`.

/// Total harga untuk `jumlah` barang seharga `harga` Rupiah.
pub fn total(harga: i64, jumlah: i64) -> i64 {
    todo!()
}

/// Jumlahkan dua nominal tanpa risiko overflow.
///
/// Kembalikan `Some(hasil)`, atau `None` jika hasilnya melewati batas `i64`.
/// Petunjuk: `a.checked_add(b)` sudah mengembalikan tepat itu.
pub fn tambah_aman(a: i64, b: i64) -> Option<i64> {
    todo!()
}

/// Pecah nominal menjadi tuple (ribuan, sisa). Contoh: 12_345 menjadi (12, 345).
///
/// Petunjuk: operator `/` pada bilangan bulat membuang sisa, dan `%` memberi sisanya.
pub fn pecah_ribuan(nominal: i64) -> (i64, i64) {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a02::*;

    #[test]
    fn total_harga() {
        assert_eq!(total(2_500, 4), 10_000);
        assert_eq!(total(3_500, 0), 0);
    }

    #[test]
    fn tambah_tanpa_overflow() {
        assert_eq!(tambah_aman(1_000, 2_500), Some(3_500));
        assert_eq!(tambah_aman(i64::MAX, 1), None);
    }

    #[test]
    fn pecah_menjadi_ribuan_dan_sisa() {
        assert_eq!(pecah_ribuan(12_345), (12, 345));
        assert_eq!(pecah_ribuan(999), (0, 999));
        assert_eq!(pecah_ribuan(5_000), (5, 0));
    }
}
