//! Contoh bab A1: program Rust pertama.
//! Jalankan: cargo run --example a01_halo

fn main() {
    let nama_toko = "Toko Berkah";
    println!("Halo, {nama_toko}!");

    // format! seperti println!, tetapi hasilnya String, bukan dicetak.
    let salam = format!("Selamat datang di {nama_toko}");
    println!("{salam} ({} huruf)", salam.len());
}
