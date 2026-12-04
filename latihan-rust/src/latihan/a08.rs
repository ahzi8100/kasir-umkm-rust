//! Latihan bab A8: trait dan generic. Panduan: docs/panduan/A08-trait-dan-generic.md
//!
//! Jalankan `cargo test a08`.

use std::fmt;

/// Nominal Rupiah.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rupiah(pub i64);

/// Tampilkan dengan titik pemisah ribuan: `Rupiah(12500)` menjadi "Rp12.500",
/// `Rupiah(0)` menjadi "Rp0", dan `Rupiah(-1500)` menjadi "-Rp1.500".
///
/// Petunjuk: ubah angka (tanpa tanda) menjadi teks dengan `to_string()`, lalu
/// sisipkan titik setiap tiga digit dari kanan. Tulis hasilnya dengan
/// `write!(f, "...")`.
impl fmt::Display for Rupiah {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Aturan diskon. Potongan tidak pernah melebihi subtotal.
pub trait Diskon {
    fn potongan(&self, subtotal: i64) -> i64;
}

/// Diskon persen, misalnya `DiskonPersen(10)` untuk 10%.
pub struct DiskonPersen(pub i64);

/// Diskon nominal tetap, misalnya `DiskonNominal(2_000)`.
pub struct DiskonNominal(pub i64);

impl Diskon for DiskonPersen {
    /// subtotal × persen / 100 (dibulatkan ke bawah).
    fn potongan(&self, subtotal: i64) -> i64 {
        todo!()
    }
}

impl Diskon for DiskonNominal {
    /// Nominalnya, tetapi paling banyak sebesar subtotal. Petunjuk: `.min(...)`.
    fn potongan(&self, subtotal: i64) -> i64 {
        todo!()
    }
}

/// Total setelah dipotong diskon apa pun yang mengimplementasikan `Diskon`.
pub fn total_setelah(subtotal: i64, diskon: &impl Diskon) -> i64 {
    todo!()
}

/// Nilai terbesar dalam daftar, atau `None` jika daftar kosong.
///
/// Fungsi ini generic: bekerja untuk `i64`, `f64`, `char`, dan tipe lain yang
/// bisa dibandingkan (`PartialOrd`) dan disalin (`Copy`).
pub fn terbesar<T: PartialOrd + Copy>(daftar: &[T]) -> Option<T> {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a08::*;

    #[test]
    fn rupiah_tampil_dengan_titik() {
        assert_eq!(Rupiah(12_500).to_string(), "Rp12.500");
        assert_eq!(Rupiah(1_000_000).to_string(), "Rp1.000.000");
        assert_eq!(Rupiah(999).to_string(), "Rp999");
        assert_eq!(Rupiah(0).to_string(), "Rp0");
        assert_eq!(Rupiah(-1_500).to_string(), "-Rp1.500");
        assert_eq!(format!("Total: {}", Rupiah(4_000)), "Total: Rp4.000");
    }

    #[test]
    fn dua_jenis_diskon_satu_trait() {
        assert_eq!(DiskonPersen(10).potongan(25_000), 2_500);
        assert_eq!(DiskonNominal(2_000).potongan(25_000), 2_000);
        assert_eq!(DiskonNominal(30_000).potongan(25_000), 25_000);
        assert_eq!(total_setelah(25_000, &DiskonPersen(10)), 22_500);
        assert_eq!(total_setelah(25_000, &DiskonNominal(30_000)), 0);
    }

    #[test]
    fn terbesar_untuk_berbagai_tipe() {
        assert_eq!(terbesar(&[3, 9, 2]), Some(9));
        assert_eq!(terbesar(&['a', 'z', 'm']), Some('z'));
        assert_eq!(terbesar(&[1.5, -2.0]), Some(1.5));
        let kosong: [i64; 0] = [];
        assert_eq!(terbesar(&kosong), None);
    }
}
