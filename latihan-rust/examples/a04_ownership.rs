//! Contoh bab A4: ownership dan borrowing.
//! Jalankan: cargo run --example a04_ownership

fn cetak_nama(nama: String) {
    println!("nama: {nama}");
} // `nama` dibuang (drop) di sini, karena fungsi ini pemiliknya.

// Sengaja `&String` agar jelas bahwa yang dipinjam adalah String milik `b`.
// Clippy akan menyarankan `&str`; alasannya dibahas di bagian String dan &str.
#[allow(clippy::ptr_arg)]
fn panjang(nama: &String) -> usize {
    nama.len()
} // `nama` hanya pinjaman; tidak ada yang dibuang.

fn tambah_tanda(nama: &mut String) {
    nama.push_str(" *");
}

fn kata_pertama(teks: &str) -> &str {
    match teks.find(' ') {
        Some(posisi) => &teks[..posisi],
        None => teks,
    }
}

fn main() {
    // Move: pemilik String berpindah.
    let a = String::from("Teh botol");
    let b = a;
    // println!("{a}"); // error[E0382]: borrow of moved value: `a`
    println!("b = {b}");

    // Clone: salinan baru di memori; keduanya tetap bisa dipakai.
    let c = b.clone();
    println!("b = {b}, c = {c}");

    // Tipe kecil seperti i64 disalin otomatis (Copy), tidak berpindah.
    let x = 5_000;
    let y = x;
    println!("x = {x}, y = {y}");

    // Memindahkan ke fungsi.
    cetak_nama(c);
    // println!("{c}"); // error: `c` sudah dipindahkan ke cetak_nama

    // Meminjam dengan &: pemilik tetap b.
    println!("panjang b: {}", panjang(&b));

    // Meminjam untuk mengubah dengan &mut.
    let mut nama = String::from("Gula");
    tambah_tanda(&mut nama);
    println!("nama: {nama}");

    // Aturan: banyak pinjaman & sekaligus, ATAU satu pinjaman &mut, tidak keduanya.
    let r1 = &nama;
    let r2 = &nama;
    println!("{r1} dan {r2}");
    // let r3 = &mut nama; // error[E0502] jika r1/r2 masih dipakai sesudahnya

    // String (dimiliki, bisa tumbuh) dan &str (pinjaman teks).
    let teks: String = String::from("Mi instan goreng");
    let kata: &str = kata_pertama(&teks);
    println!("kata pertama: {kata}");

    // Literal teks adalah &str yang hidup selama program berjalan.
    let literal: &str = "Kopi susu";
    println!("{}", kata_pertama(literal));

    // Slice array.
    let nominal = [20_000, 50_000, 100_000];
    let dua_pertama: &[i32] = &nominal[..2];
    println!("{dua_pertama:?}");
}
