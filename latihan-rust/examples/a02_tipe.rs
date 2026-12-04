//! Contoh bab A2: variabel dan tipe.
//! Jalankan: cargo run --example a02_tipe

/// Konstanta: nilainya tetap, tipenya wajib ditulis, namanya HURUF_BESAR.
const MAKS_ITEM_KERANJANG: u32 = 100;

fn main() {
    // let membuat variabel. Bawaannya tidak bisa diubah (immutable).
    let harga = 3_500; // garis bawah hanya pemisah agar mudah dibaca
    // harga = 4_000;  // error[E0384]: cannot assign twice to immutable variable

    // mut membuat variabel bisa diubah.
    let mut jumlah = 1;
    jumlah += 1;
    println!("{jumlah} × {harga} = {}", jumlah * harga);

    // Shadowing: let dengan nama yang sama membuat variabel baru,
    // boleh dengan tipe berbeda.
    let isian = " 2500 ";
    let isian: i64 = isian.trim().parse().unwrap_or(0);
    println!("isian sebagai angka: {isian}");

    // Tipe angka: i32, i64 (bertanda), u8, u32, usize (tanpa tanda), f64 (pecahan).
    let selisih: i32 = -3; // selisih stok opname bisa negatif
    let rupiah: i64 = 1_500_000;
    let persen: f64 = 2.5; // jangan pakai f64 untuk uang (lihat bab ini)
    println!("selisih {selisih}, rupiah {rupiah}, persen {persen}");

    // bool dan char.
    let aktif: bool = true;
    let huruf: char = 'R';
    println!("aktif {aktif}, huruf {huruf}");

    // Tuple: beberapa nilai berbeda tipe dalam satu ikatan.
    let produk: (&str, i64) = ("Teh botol", 5_000);
    let (nama, harga_teh) = produk; // destructuring
    println!("{nama}: {harga_teh} (atau {})", produk.1);

    // Array: panjang tetap, tipe sama.
    let nominal_cepat = [20_000, 50_000, 100_000];
    println!(
        "nominal pertama {}, ada {}",
        nominal_cepat[0],
        nominal_cepat.len()
    );

    println!("maksimal {MAKS_ITEM_KERANJANG} item");

    // Overflow: i32 paling besar 2.147.483.647.
    let besar: i32 = i32::MAX;
    // besar + 1 membuat program panic di mode debug.
    // checked_add mengembalikan None alih-alih panic.
    println!("{:?}", besar.checked_add(1)); // None
    println!("{:?}", 2_i32.checked_add(3)); // Some(5)

    // Mengapa uang tidak pakai f64:
    println!("0.1 + 0.2 = {}", 0.1 + 0.2); // 0.30000000000000004
}
