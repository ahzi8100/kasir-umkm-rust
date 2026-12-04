//! Jawaban latihan A11.

use std::sync::{Arc, Mutex};
use std::time::Duration;

pub async fn ambil_omzet(toko: u32) -> i64 {
    tokio::time::sleep(Duration::from_millis(50)).await;
    i64::from(toko) * 1_000
}

pub async fn omzet_bersamaan(toko: &[u32]) -> i64 {
    // Semua tugas dimulai dulu; baru setelah itu ditunggu.
    let handle: Vec<_> = toko.iter().map(|&t| tokio::spawn(ambil_omzet(t))).collect();
    let mut total = 0;
    for h in handle {
        total += h.await.unwrap();
    }
    total
}

pub fn hitung_bersama(jumlah_thread: usize, per_thread: usize) -> usize {
    let penghitung = Arc::new(Mutex::new(0));
    let mut thread = Vec::new();
    for _ in 0..jumlah_thread {
        let penghitung = Arc::clone(&penghitung);
        thread.push(std::thread::spawn(move || {
            for _ in 0..per_thread {
                *penghitung.lock().unwrap() += 1;
            }
        }));
    }
    for t in thread {
        t.join().unwrap();
    }
    *penghitung.lock().unwrap()
}

pub fn hitung_berat(n: u64) -> u64 {
    (1..=n).map(|i| i % 7).sum()
}

pub async fn berat_di_latar(n: u64) -> u64 {
    tokio::task::spawn_blocking(move || hitung_berat(n))
        .await
        .unwrap()
}
