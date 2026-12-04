//! Latihan bab A9: modul dan crate. Panduan: docs/panduan/A09-modul-dan-crate.md
//!
//! Jalankan `cargo test a09`.

/// Modul berisi perhitungan harga.
pub mod harga {
    /// Harga ditambah pajak `persen`, dibulatkan ke bawah.
    /// Contoh: 10_000 dengan pajak 11 menjadi 11_100.
    pub fn dengan_pajak(harga: i64, persen: i64) -> i64 {
        todo!()
    }
}

/// Modul berisi format struk. Modul ini memakai fungsi dari modul `harga`.
pub mod struk {
    // `super` berarti modul induk (file ini). Baris ini membuat
    // `dengan_pajak` bisa dipanggil tanpa menulis `super::harga::` lagi.
    use super::harga::dengan_pajak;

    /// Satu baris struk: "<nama>: <harga setelah pajak 11%>".
    /// Contoh: ("Teh", 10_000) menjadi "Teh: 11100".
    pub fn baris(nama: &str, harga: i64) -> String {
        todo!()
    }
}

/// Versi paket ini, sesuai `version` di `Cargo.toml`.
///
/// Petunjuk: makro `env!("CARGO_PKG_VERSION")` dibaca saat kompilasi.
pub fn versi_paket() -> &'static str {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a09::*;

    #[test]
    fn pajak_lewat_path_modul() {
        assert_eq!(harga::dengan_pajak(10_000, 11), 11_100);
        assert_eq!(harga::dengan_pajak(999, 11), 1_108);
    }

    #[test]
    fn struk_memakai_modul_harga() {
        assert_eq!(struk::baris("Teh", 10_000), "Teh: 11100");
    }

    #[test]
    fn versi_dari_cargo_toml() {
        assert_eq!(versi_paket(), "0.1.0");
    }
}
