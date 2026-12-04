//! Jawaban latihan A5.

#[derive(Debug, Clone, PartialEq)]
pub struct Produk {
    pub nama: String,
    pub harga: i64,
    pub stok: i32,
}

impl Produk {
    pub fn baru(nama: &str, harga: i64, stok: i32) -> Produk {
        Produk {
            nama: nama.to_string(),
            harga,
            stok,
        }
    }

    pub fn nilai_stok(&self) -> i64 {
        self.harga * i64::from(self.stok)
    }

    pub fn jual(&mut self, jumlah: i32) -> bool {
        if jumlah <= self.stok {
            self.stok -= jumlah;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pembayaran {
    Tunai { dibayar: i64 },
    Qris,
    Transfer { bank: String },
}

pub fn keterangan(bayar: &Pembayaran) -> String {
    match bayar {
        Pembayaran::Tunai { dibayar } => format!("Tunai Rp{dibayar}"),
        Pembayaran::Qris => "QRIS".to_string(),
        Pembayaran::Transfer { bank } => format!("Transfer {bank}"),
    }
}

pub fn cari_harga(daftar: &[Produk], nama: &str) -> Option<i64> {
    for produk in daftar {
        if produk.nama == nama {
            return Some(produk.harga);
        }
    }
    None
}
