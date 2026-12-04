//! Contoh bab A12: tes unit.
//! Jalankan programnya: cargo run --example a12_tes
//! Jalankan tesnya:     cargo test --example a12_tes

/// Kembalian untuk pembayaran tunai, atau None jika uangnya kurang.
fn kembalian(total: i64, dibayar: i64) -> Option<i64> {
    if dibayar < total {
        None
    } else {
        Some(dibayar - total)
    }
}

fn main() {
    println!("{:?}", kembalian(11_000, 20_000));
}

// #[cfg(test)]: modul ini hanya dikompilasi saat `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kembalian_uang_lebih() {
        assert_eq!(kembalian(11_000, 20_000), Some(9_000));
    }

    #[test]
    fn kembalian_uang_pas() {
        assert_eq!(kembalian(11_000, 11_000), Some(0));
    }

    #[test]
    fn uang_kurang_tidak_ada_kembalian() {
        assert!(kembalian(11_000, 10_000).is_none());
    }

    #[test]
    #[should_panic(expected = "attempt to subtract with overflow")]
    fn contoh_tes_yang_harus_panic() {
        // Di mode debug, overflow membuat panic; tes ini memastikannya.
        let kecil = std::hint::black_box(i64::MIN);
        let _ = kecil - 1;
    }
}
