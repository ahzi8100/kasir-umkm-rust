//! Latihan bab A11: async dan konkurensi. Panduan: docs/panduan/A11-async-dan-konkurensi.md
//!
//! Jalankan `cargo test a11`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Sudah jadi: pura-pura mengambil omzet satu toko dari server, butuh 50 ms.
pub async fn ambil_omzet(toko: u32) -> i64 {
    tokio::time::sleep(Duration::from_millis(50)).await;
    i64::from(toko) * 1_000
}

/// Jumlah omzet semua toko. Ambil semuanya **bersamaan**: jalankan
/// `ambil_omzet` untuk setiap toko dengan `tokio::spawn`, simpan handle-nya di
/// `Vec`, lalu `.await` satu per satu dan jumlahkan.
///
/// Lima toko satu per satu butuh 250 ms; bersamaan cukup sekitar 50 ms. Tesnya
/// memeriksa waktu ini.
///
/// Petunjuk: `handle.await` menghasilkan `Result`, karena tugasnya bisa panic.
/// Di latihan ini boleh memakai `.unwrap()`.
pub async fn omzet_bersamaan(toko: &[u32]) -> i64 {
    todo!()
}

/// Jalankan `jumlah_thread` thread (`std::thread::spawn`). Setiap thread
/// menambah satu penghitung bersama sebanyak `per_thread` kali. Tunggu semua
/// thread selesai (`join`), lalu kembalikan nilai akhir penghitung.
///
/// Petunjuk: penghitungnya `Arc<Mutex<usize>>`; clone `Arc` untuk setiap thread.
pub fn hitung_bersama(jumlah_thread: usize, per_thread: usize) -> usize {
    todo!()
}

/// Sudah jadi: pekerjaan berat untuk CPU.
pub fn hitung_berat(n: u64) -> u64 {
    (1..=n).map(|i| i % 7).sum()
}

/// Jalankan `hitung_berat(n)` di thread khusus lewat
/// `tokio::task::spawn_blocking`, supaya thread async tidak tertahan, lalu
/// kembalikan hasilnya.
pub async fn berat_di_latar(n: u64) -> u64 {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a11::*;
    use std::time::Instant;

    #[tokio::test]
    async fn omzet_diambil_bersamaan() {
        let mulai = Instant::now();
        let total = omzet_bersamaan(&[1, 2, 3, 4, 5]).await;
        assert_eq!(total, 15_000);
        assert!(
            mulai.elapsed().as_millis() < 200,
            "butuh {} ms; apakah toko diambil satu per satu?",
            mulai.elapsed().as_millis()
        );
    }

    #[test]
    fn penghitung_bersama_tidak_kehilangan_tambahan() {
        assert_eq!(hitung_bersama(8, 1_000), 8_000);
        assert_eq!(hitung_bersama(1, 0), 0);
    }

    #[tokio::test]
    async fn pekerjaan_berat_di_spawn_blocking() {
        assert_eq!(berat_di_latar(1_000).await, hitung_berat(1_000));
    }
}
