//! Latihan bab A5: struct dan enum. Panduan: docs/panduan/A05-struct-dan-enum.md
//!
//! Jalankan `cargo test a05`.

/// Produk di toko.
#[derive(Debug, Clone, PartialEq)]
pub struct Produk {
    pub nama: String,
    pub harga: i64,
    pub stok: i32,
}

impl Produk {
    /// Buat produk baru dari nama, harga, dan stok.
    pub fn baru(nama: &str, harga: i64, stok: i32) -> Produk {
        todo!()
    }

    /// Nilai stok: harga × stok.
    ///
    /// Petunjuk: `stok` bertipe `i32`, ubah dulu dengan `i64::from(self.stok)`.
    pub fn nilai_stok(&self) -> i64 {
        todo!()
    }

    /// Jual `jumlah` barang. Jika stok cukup, kurangi stok lalu kembalikan
    /// `true`. Jika tidak cukup, stok tidak berubah dan kembalikan `false`.
    pub fn jual(&mut self, jumlah: i32) -> bool {
        todo!()
    }
}

/// Cara pelanggan membayar. Setiap varian bisa membawa data yang berbeda.
#[derive(Debug, Clone, PartialEq)]
pub enum Pembayaran {
    Tunai { dibayar: i64 },
    Qris,
    Transfer { bank: String },
}

/// Keterangan pembayaran untuk struk:
///
/// - `Tunai { dibayar: 20000 }` → "Tunai Rp20000"
/// - `Qris` → "QRIS"
/// - `Transfer { bank: "BRI" }` → "Transfer BRI"
pub fn keterangan(bayar: &Pembayaran) -> String {
    todo!()
}

/// Harga produk bernama `nama`, atau `None` jika tidak ada di daftar.
///
/// Petunjuk: perulangan `for produk in daftar`.
pub fn cari_harga(daftar: &[Produk], nama: &str) -> Option<i64> {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a05::*;

    #[test]
    fn produk_baru_dan_nilai_stok() {
        let teh = Produk::baru("Teh botol", 5_000, 12);
        assert_eq!(teh.nama, "Teh botol");
        assert_eq!(teh.nilai_stok(), 60_000);
    }

    #[test]
    fn jual_hanya_jika_stok_cukup() {
        let mut roti = Produk::baru("Roti", 4_000, 3);
        assert!(roti.jual(2));
        assert_eq!(roti.stok, 1);
        assert!(!roti.jual(2));
        assert_eq!(roti.stok, 1, "stok tidak berubah jika tidak cukup");
    }

    #[test]
    fn keterangan_setiap_varian() {
        assert_eq!(
            keterangan(&Pembayaran::Tunai { dibayar: 20_000 }),
            "Tunai Rp20000"
        );
        assert_eq!(keterangan(&Pembayaran::Qris), "QRIS");
        let transfer = Pembayaran::Transfer {
            bank: "BRI".to_string(),
        };
        assert_eq!(keterangan(&transfer), "Transfer BRI");
    }

    #[test]
    fn cari_harga_dengan_option() {
        let daftar = vec![
            Produk::baru("Teh", 5_000, 1),
            Produk::baru("Kopi", 7_000, 1),
        ];
        assert_eq!(cari_harga(&daftar, "Kopi"), Some(7_000));
        assert_eq!(cari_harga(&daftar, "Susu"), None);
    }
}
