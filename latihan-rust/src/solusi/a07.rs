//! Jawaban latihan A7.

use std::collections::HashMap;

pub fn total_keranjang(item: &[(i64, i64)]) -> i64 {
    item.iter().map(|(harga, jumlah)| harga * jumlah).sum()
}

pub fn stok_menipis(produk: &[(String, i32)], batas: i32) -> Vec<String> {
    produk
        .iter()
        .filter(|(_, stok)| *stok <= batas)
        .map(|(nama, _)| nama.clone())
        .collect()
}

pub fn hitung_metode(metode: &[&str]) -> HashMap<String, usize> {
    let mut hitungan = HashMap::new();
    for m in metode {
        *hitungan.entry(m.to_string()).or_insert(0) += 1;
    }
    hitungan
}
