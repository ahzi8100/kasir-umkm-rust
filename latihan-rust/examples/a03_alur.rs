//! Contoh bab A3: fungsi dan alur.
//! Jalankan: cargo run --example a03_alur

/// Fungsi dengan parameter dan nilai kembali. Baris terakhir tanpa titik koma
/// adalah nilai yang dikembalikan.
fn subtotal(harga: i64, jumlah: i64) -> i64 {
    harga * jumlah
}

/// Fungsi tanpa nilai kembali (sebenarnya mengembalikan `()`).
fn cetak_garis() {
    println!("------------------");
}

fn main() {
    cetak_garis();
    println!("subtotal: {}", subtotal(3_500, 2));

    // if adalah ekspresi: hasilnya bisa disimpan.
    let stok = 3;
    let status = if stok == 0 {
        "habis"
    } else if stok <= 5 {
        "menipis"
    } else {
        "aman"
    };
    println!("status stok: {status}");

    // Blok { } juga ekspresi.
    let total = {
        let a = subtotal(3_500, 2);
        let b = subtotal(4_000, 1);
        a + b
    };
    println!("total: {total}");

    // loop berulang sampai break; break bisa membawa nilai.
    let mut uang = 0;
    let lembar = loop {
        uang += 20_000;
        if uang >= 50_000 {
            break uang / 20_000;
        }
    };
    println!("butuh {lembar} lembar 20 ribu");

    // while berulang selama kondisinya benar.
    let mut sisa = 3;
    while sisa > 0 {
        println!("sisa {sisa}");
        sisa -= 1;
    }

    // for berjalan di atas range atau koleksi.
    for nomor in 1..=3 {
        println!("antrean {nomor}");
    }
    for nominal in [20_000, 50_000, 100_000] {
        println!("tombol Rp{nominal}");
    }

    // match: membandingkan dengan beberapa pola; semua kemungkinan wajib ditangani.
    let kode = 2;
    let metode = match kode {
        1 => "Tunai",
        2 => "QRIS",
        3 | 4 => "Transfer atau debit",
        _ => "Tidak dikenal",
    };
    println!("metode: {metode}");

    let jam = 14;
    let salam = match jam {
        0..=10 => "Selamat pagi",
        11..=14 => "Selamat siang",
        15..=18 => "Selamat sore",
        _ => "Selamat malam",
    };
    println!("{salam}");
}
