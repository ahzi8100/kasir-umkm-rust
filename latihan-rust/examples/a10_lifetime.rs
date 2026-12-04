//! Contoh bab A10: lifetime.
//! Jalankan: cargo run --example a10_lifetime

/// Tanpa `'a`, compiler tidak tahu hasilnya meminjam dari `a` atau dari `b`.
/// Dengan `'a`: hasilnya hidup paling lama selama yang terpendek di antara keduanya.
fn lebih_panjang<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() > a.len() { b } else { a }
}

/// Satu input referensi: lifetime tidak perlu ditulis (lifetime elision).
/// Compiler menganggap hasilnya meminjam dari `teks`.
fn tanpa_spasi(teks: &str) -> &str {
    teks.trim()
}

/// Struct yang menyimpan referensi wajib menyebut lifetime-nya.
struct BarisStruk<'a> {
    nama: &'a str,
    harga: i64,
}

impl<'a> BarisStruk<'a> {
    fn nama(&self) -> &'a str {
        self.nama
    }
}

/// 'static: hidup selama program berjalan. Literal teks selalu 'static.
fn salam_toko() -> &'static str {
    "Terima kasih, selamat belanja kembali"
}

fn main() {
    let a = String::from("Teh botol");
    let hasil;
    {
        let b = String::from("Kopi");
        hasil = lebih_panjang(&a, &b);
        println!("lebih panjang: {hasil}");
    }
    // println!("{hasil}"); // error[E0597]: `b` does not live long enough
    // (hasil bisa saja meminjam dari b, yang sudah dibuang di akhir blok)

    println!("[{}]", tanpa_spasi("  Gula pasir  "));

    let nama = String::from("Roti tawar");
    let baris = BarisStruk {
        nama: &nama,
        harga: 15_000,
    };
    println!("{} ... {}", baris.nama(), baris.harga);
    // drop(nama); // error[E0505] jika `baris` masih dipakai sesudahnya

    println!("{}", salam_toko());
}
