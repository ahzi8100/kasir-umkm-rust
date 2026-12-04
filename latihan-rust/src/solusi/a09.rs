//! Jawaban latihan A9.

pub mod harga {
    pub fn dengan_pajak(harga: i64, persen: i64) -> i64 {
        harga + harga * persen / 100
    }
}

pub mod struk {
    use super::harga::dengan_pajak;

    pub fn baris(nama: &str, harga: i64) -> String {
        format!("{nama}: {}", dengan_pajak(harga, 11))
    }
}

pub fn versi_paket() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
