//! Contoh bab A5: struct, enum, match, dan Option.
//! Jalankan: cargo run --example a05_struct_enum

/// Struct: beberapa data yang membentuk satu benda.
#[derive(Debug)]
struct ItemKeranjang {
    nama: String,
    harga: i64,
    jumlah: i64,
}

impl ItemKeranjang {
    /// Fungsi terkait (tanpa self), biasa dipakai sebagai konstruktor.
    fn baru(nama: &str, harga: i64) -> ItemKeranjang {
        ItemKeranjang {
            nama: nama.to_string(),
            harga,
            jumlah: 1,
        }
    }

    /// Method yang hanya membaca: &self.
    fn subtotal(&self) -> i64 {
        self.harga * self.jumlah
    }

    /// Method yang mengubah: &mut self.
    fn tambah(&mut self, jumlah: i64) {
        self.jumlah += jumlah;
    }
}

/// Enum: nilai yang berupa SALAH SATU dari beberapa varian.
/// Setiap varian boleh membawa data yang berbeda.
#[derive(Debug)]
enum Metode {
    Tunai { dibayar: i64 },
    Qris,
    Transfer(String),
}

fn kembalian(total: i64, metode: &Metode) -> i64 {
    match metode {
        Metode::Tunai { dibayar } => dibayar - total,
        Metode::Qris | Metode::Transfer(_) => 0,
    }
}

/// Option: ada nilai (Some) atau tidak ada (None). Pengganti null.
// Versi singkatnya memakai iterator: `daftar.iter().find(|i| i.nama == nama)`
// (bab A7). Di sini ditulis panjang agar Some dan None terlihat jelas.
#[allow(clippy::manual_find)]
fn cari<'a>(daftar: &'a [ItemKeranjang], nama: &str) -> Option<&'a ItemKeranjang> {
    for item in daftar {
        if item.nama == nama {
            return Some(item);
        }
    }
    None
}

fn main() {
    let mut teh = ItemKeranjang::baru("Teh botol", 5_000);
    teh.tambah(2);
    println!("{teh:?}");
    println!("subtotal {}: {}", teh.nama, teh.subtotal());

    let daftar = vec![teh, ItemKeranjang::baru("Roti", 4_000)];
    let total: i64 = daftar.iter().map(|i| i.subtotal()).sum();

    let bayar = Metode::Tunai { dibayar: 20_000 };
    println!("{bayar:?}: kembalian {}", kembalian(total, &bayar));
    let transfer = Metode::Transfer("BRI".to_string());
    println!("{transfer:?}: kembalian {}", kembalian(total, &transfer));
    // if let juga bisa mengambil data dari dalam varian enum.
    if let Metode::Transfer(bank) = &transfer {
        println!("transfer lewat {bank}");
    }
    println!("{:?}", Metode::Qris);

    // match pada Option.
    match cari(&daftar, "Roti") {
        Some(item) => println!("ketemu, harga {}", item.harga),
        None => println!("tidak ada"),
    }

    // if let: match yang hanya peduli satu pola.
    if let Some(item) = cari(&daftar, "Kopi") {
        println!("harga kopi {}", item.harga);
    } else {
        println!("kopi tidak ada di keranjang");
    }

    // Method bawaan Option.
    let harga_kopi = cari(&daftar, "Kopi").map(|i| i.harga).unwrap_or(0);
    println!("harga kopi atau 0: {harga_kopi}");
}
