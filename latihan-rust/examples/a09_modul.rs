//! Contoh bab A9: modul, pub, use, dan super.
//! Jalankan: cargo run --example a09_modul
//!
//! Di proyek sungguhan setiap modul biasanya satu file (src/uang.rs). Di sini
//! semuanya ditulis di satu file dengan `mod nama { ... }` agar mudah dibaca.

mod uang {
    /// pub: bisa dipakai dari luar modul `uang`.
    pub fn format_rupiah(nominal: i64) -> String {
        format!("Rp{}", pisah_ribuan(nominal))
    }

    /// Tanpa pub: hanya bisa dipakai di dalam modul `uang`.
    fn pisah_ribuan(nominal: i64) -> String {
        let teks = nominal.to_string();
        let mut hasil = String::new();
        for (i, c) in teks.chars().enumerate() {
            if i > 0 && (teks.len() - i).is_multiple_of(3) {
                hasil.push('.');
            }
            hasil.push(c);
        }
        hasil
    }

    pub mod pajak {
        /// super: modul induk (`uang`). Modul anak boleh memakai fungsi
        /// privat milik induknya.
        pub fn dengan_ppn(nominal: i64) -> String {
            let total = nominal + nominal * 11 / 100;
            format!("Rp{} (termasuk PPN)", super::pisah_ribuan(total))
        }
    }
}

// use membuat nama pendek untuk path yang panjang.
use uang::format_rupiah;
use uang::pajak;

fn main() {
    println!("{}", format_rupiah(1_250_000));
    println!("{}", pajak::dengan_ppn(100_000));
    // println!("{}", uang::pisah_ribuan(5)); // error[E0603]: function `pisah_ribuan` is private

    // Crate lain dipakai dengan path-nya juga, misalnya pustaka standar:
    let sekarang = std::time::Instant::now();
    println!("selesai dalam {:?}", sekarang.elapsed());
}
