//! Contoh bab A6: Result, operator ?, dan error kustom dengan thiserror.
//! Jalankan: cargo run --example a06_error

use thiserror::Error;

/// Error kustom. `#[error(...)]` menentukan pesan saat ditampilkan.
#[derive(Debug, Error)]
enum ErrorKasir {
    #[error("jumlah \"{0}\" bukan angka")]
    BukanAngka(String),
    #[error("stok {nama} tinggal {sisa}")]
    StokKurang { nama: String, sisa: i32 },
}

/// Result<T, E>: berhasil dengan nilai T (Ok), atau gagal dengan error E (Err).
fn baca_jumlah(teks: &str) -> Result<i32, ErrorKasir> {
    teks.trim()
        .parse::<i32>()
        .map_err(|_| ErrorKasir::BukanAngka(teks.to_string()))
}

fn cek_stok(nama: &str, stok: i32, diminta: i32) -> Result<(), ErrorKasir> {
    if diminta > stok {
        return Err(ErrorKasir::StokKurang {
            nama: nama.to_string(),
            sisa: stok,
        });
    }
    Ok(())
}

/// Operator `?`: jika hasilnya Err, langsung kembalikan error itu dari fungsi
/// ini; jika Ok, ambil nilainya dan lanjut.
fn tambah_ke_keranjang(nama: &str, stok: i32, isian: &str) -> Result<i32, ErrorKasir> {
    let jumlah = baca_jumlah(isian)?;
    cek_stok(nama, stok, jumlah)?;
    Ok(jumlah)
}

fn main() {
    for isian in ["2", "dua", "10"] {
        match tambah_ke_keranjang("Teh botol", 5, isian) {
            Ok(jumlah) => println!("{isian:>4}: masuk keranjang {jumlah}"),
            Err(error) => println!("{isian:>4}: gagal, {error}"),
        }
    }

    // unwrap() mengambil nilai Ok, tetapi panic (program berhenti) jika Err.
    // Aman di sini karena "7" pasti angka; di kode aplikasi, hindari.
    let tujuh: i32 = "7".parse().unwrap();
    println!("tujuh = {tujuh}");

    // Cara aman tanpa panic: unwrap_or memberi nilai cadangan.
    let nol: i32 = "abc".parse().unwrap_or(0);
    println!("nol = {nol}");

    // panic! untuk keadaan yang seharusnya mustahil (bug), bukan untuk input salah.
    let diskon = 10;
    if diskon > 100 {
        panic!("diskon lebih dari 100% tidak mungkin: {diskon}");
    }
}
