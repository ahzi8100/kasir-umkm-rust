//! Jawaban latihan A8.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rupiah(pub i64);

impl fmt::Display for Rupiah {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // unsigned_abs() juga aman untuk i64::MIN, yang tidak punya pasangan positif.
        let digit = self.0.unsigned_abs().to_string();
        let mut hasil = String::new();
        for (i, c) in digit.chars().enumerate() {
            // Sisipkan titik jika sisa digit di kanan c adalah kelipatan tiga.
            if i > 0 && (digit.len() - i).is_multiple_of(3) {
                hasil.push('.');
            }
            hasil.push(c);
        }
        let tanda = if self.0 < 0 { "-" } else { "" };
        write!(f, "{tanda}Rp{hasil}")
    }
}

pub trait Diskon {
    fn potongan(&self, subtotal: i64) -> i64;
}

pub struct DiskonPersen(pub i64);

pub struct DiskonNominal(pub i64);

impl Diskon for DiskonPersen {
    fn potongan(&self, subtotal: i64) -> i64 {
        subtotal * self.0 / 100
    }
}

impl Diskon for DiskonNominal {
    fn potongan(&self, subtotal: i64) -> i64 {
        self.0.min(subtotal)
    }
}

pub fn total_setelah(subtotal: i64, diskon: &impl Diskon) -> i64 {
    subtotal - diskon.potongan(subtotal)
}

pub fn terbesar<T: PartialOrd + Copy>(daftar: &[T]) -> Option<T> {
    let mut hasil = *daftar.first()?;
    for &nilai in daftar {
        if nilai > hasil {
            hasil = nilai;
        }
    }
    Some(hasil)
}
