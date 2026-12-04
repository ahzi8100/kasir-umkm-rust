//! Isi keranjang belanja kasir.

/// Satu produk di keranjang, dengan data produk saat ini (harga terkini).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ItemKeranjang {
    pub produk_id: i64,
    pub nama: String,
    pub satuan: String,
    pub harga_jual: i64,
    pub stok: i32,
    pub aktif: bool,
    pub jumlah: i32,
}

/// Item keranjang beserta subtotalnya (harga × jumlah) yang sudah dihitung.
#[derive(Debug, Clone)]
pub struct BarisKeranjang {
    pub item: ItemKeranjang,
    pub subtotal: i64,
}

/// Seluruh isi keranjang seorang kasir.
#[derive(Debug, Clone, Default)]
pub struct Keranjang {
    pub baris: Vec<BarisKeranjang>,
    pub subtotal: i64,
}

impl Keranjang {
    pub fn kosong(&self) -> bool {
        self.baris.is_empty()
    }

    /// Jumlah seluruh barang (bukan jumlah jenis produk).
    pub fn jumlah_barang(&self) -> i64 {
        self.baris.iter().map(|b| i64::from(b.item.jumlah)).sum()
    }
}
