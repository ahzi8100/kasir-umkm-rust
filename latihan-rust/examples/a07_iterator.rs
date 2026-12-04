//! Contoh bab A7: Vec, HashMap, closure, dan iterator.
//! Jalankan: cargo run --example a07_iterator

// Contoh ini sengaja memakai `push` satu per satu dan makro `vec!` agar keduanya
// terlihat. Clippy menyarankan bentuk yang lebih ringkas (`vec![...]` langsung,
// atau array biasa), jadi sarannya dimatikan khusus untuk file ini.
#![allow(clippy::vec_init_then_push, clippy::useless_vec)]

use std::collections::HashMap;

fn main() {
    // Vec: daftar yang bisa bertambah.
    let mut harga: Vec<i64> = Vec::new();
    harga.push(3_500);
    harga.push(4_000);
    harga.push(12_000);
    println!(
        "{harga:?}, ada {}, pertama {:?}",
        harga.len(),
        harga.first()
    );

    // Makro vec! untuk isi awal.
    let stok = vec![("Teh", 12), ("Gula", 2), ("Kopi", 5)];

    // Closure: fungsi tanpa nama yang bisa memakai variabel di sekitarnya.
    let batas = 5;
    let menipis = |s: i32| s <= batas;
    println!("2 menipis? {}", menipis(2));

    // Iterator: rangkaian langkah atas setiap elemen.
    let total: i64 = harga.iter().sum();
    let dengan_pajak: Vec<i64> = harga.iter().map(|h| h + h * 11 / 100).collect();
    let nama_menipis: Vec<&str> = stok
        .iter()
        .filter(|(_, s)| menipis(*s))
        .map(|(nama, _)| *nama)
        .collect();
    println!("total {total}, dengan pajak {dengan_pajak:?}");
    println!("menipis: {nama_menipis:?}");

    // Iterator itu malas: tidak ada yang dikerjakan sampai ada sum/collect/for.
    let termahal = harga.iter().max();
    let ada_di_atas_10rb = harga.iter().any(|&h| h > 10_000);
    println!("termahal {termahal:?}, ada di atas 10rb? {ada_di_atas_10rb}");

    // enumerate memberi nomor urut.
    for (i, h) in harga.iter().enumerate() {
        println!("{}. {h}", i + 1);
    }

    // HashMap: pasangan kunci → nilai.
    let mut omzet: HashMap<&str, i64> = HashMap::new();
    for (metode, nilai) in [("tunai", 20_000), ("qris", 14_000), ("tunai", 15_000)] {
        *omzet.entry(metode).or_insert(0) += nilai;
    }
    println!("omzet tunai: {:?}", omzet.get("tunai"));
    println!("omzet debit: {:?}", omzet.get("debit"));
}
