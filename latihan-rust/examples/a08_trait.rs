//! Contoh bab A8: trait, impl Trait, derive, Display, generic, dan where.
//! Jalankan: cargo run --example a08_trait

use std::fmt;

/// derive meminta compiler menulis implementasi trait umum secara otomatis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Peran {
    Kasir,
    Pemilik,
}

/// Display menentukan tampilan untuk pengguna ({}); Debug untuk programmer ({:?}).
impl fmt::Display for Peran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let teks = match self {
            Peran::Kasir => "Kasir",
            Peran::Pemilik => "Pemilik",
        };
        write!(f, "{teks}")
    }
}

/// Trait: daftar kemampuan yang bisa dimiliki banyak tipe.
trait Ringkasan {
    fn ringkas(&self) -> String;

    /// Method dengan isi bawaan; tipe boleh menimpanya.
    fn cetak(&self) {
        println!("» {}", self.ringkas());
    }
}

struct Produk {
    nama: String,
    harga: i64,
}

struct Transaksi {
    nomor: String,
    total: i64,
}

impl Ringkasan for Produk {
    fn ringkas(&self) -> String {
        format!("{} ({})", self.nama, self.harga)
    }
}

impl Ringkasan for Transaksi {
    fn ringkas(&self) -> String {
        format!("{} total {}", self.nomor, self.total)
    }
}

/// impl Trait: "tipe apa pun yang punya kemampuan Ringkasan".
fn tampilkan(benda: &impl Ringkasan) {
    benda.cetak();
}

/// Generic: satu fungsi untuk banyak tipe, dengan syarat (trait bound).
fn termurah<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a <= b { a } else { b }
}

/// Bentuk panjang dari `fn tampilkan(benda: &impl Ringkasan)`: parameter
/// generic `T` dengan syarat `T: Ringkasan`. Artinya sama persis.
fn tampilkan_generic<T: Ringkasan>(benda: &T) {
    benda.cetak();
}

/// `where` memindahkan syarat ke bawah tanda tangan, agar tetap mudah dibaca
/// saat syaratnya banyak. Di sini T wajib punya Display ({}) dan Debug ({:?}).
fn label<T>(nilai: T) -> String
where
    T: fmt::Display + fmt::Debug,
{
    format!("{nilai} / {nilai:?}")
}

/// Generic untuk koleksi: semua isi `daftar` bertipe T yang sama.
fn cetak_semua<T>(daftar: &[T])
where
    T: Ringkasan,
{
    for benda in daftar {
        benda.cetak();
    }
}

fn main() {
    println!("{} / {:?}", Peran::Pemilik, Peran::Pemilik);
    println!("kasir < pemilik? {}", Peran::Kasir < Peran::Pemilik);

    let teh = Produk {
        nama: "Teh botol".to_string(),
        harga: 5_000,
    };
    let trx = Transaksi {
        nomor: "TRX-20261204-000001".to_string(),
        total: 11_000,
    };
    tampilkan(&teh);
    tampilkan(&trx);

    println!("termurah: {}", termurah(5_000, 3_500));
    println!("termurah: {}", termurah(2.5, 1.5));

    tampilkan_generic(&teh);
    println!("{}", label(Peran::Kasir));
    let rak = vec![
        Produk {
            nama: "Gula".to_string(),
            harga: 15_000,
        },
        Produk {
            nama: "Kopi".to_string(),
            harga: 2_500,
        },
    ];
    cetak_semua(&rak);
}
