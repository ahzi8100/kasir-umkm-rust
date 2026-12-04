//! Latihan bab A1: persiapan. Panduan: docs/panduan/A01-persiapan.md
//!
//! Ganti `todo!()` dengan kode yang benar, lalu jalankan `cargo test a01`.

/// Kembalikan salam "Halo, <nama>!".
///
/// Petunjuk: makro `format!` bekerja seperti `println!`, tetapi hasilnya
/// berupa `String`, bukan dicetak.
pub fn salam(nama: &str) -> String {
    todo!()
}

/// Kembalikan luas persegi panjang.
pub fn luas(panjang: u32, lebar: u32) -> u32 {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a01::*;

    #[test]
    fn salam_memakai_nama() {
        assert_eq!(salam("Ani"), "Halo, Ani!");
        assert_eq!(salam("Toko Berkah"), "Halo, Toko Berkah!");
    }

    #[test]
    fn luas_persegi_panjang() {
        assert_eq!(luas(3, 4), 12);
        assert_eq!(luas(0, 9), 0);
    }
}
