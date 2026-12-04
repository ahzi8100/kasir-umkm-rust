//! Contoh bab A11: async/await, tokio, spawn, async move, Send,
//! spawn_blocking, Arc, dan Mutex.
//! Jalankan: cargo run --example a11_async

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Fungsi async: memanggilnya menghasilkan "future" yang belum berjalan;
/// `.await` menjalankannya sampai selesai.
async fn ambil_data(nama: &str, ms: u64) -> String {
    // Selama menunggu, thread bebas mengerjakan tugas lain.
    tokio::time::sleep(Duration::from_millis(ms)).await;
    format!("data {nama}")
}

fn hitung_berat() -> u64 {
    (1..=5_000_000_u64).map(|i| i % 3).sum()
}

/// #[tokio::main] menyalakan runtime tokio lalu menjalankan main yang async.
#[tokio::main]
async fn main() {
    // Berurutan: total ±200 ms.
    let mulai = Instant::now();
    let a = ambil_data("produk", 100).await;
    let b = ambil_data("stok", 100).await;
    println!("{a}, {b}: {:?} (berurutan)", mulai.elapsed());

    // Bersamaan dengan tokio::spawn: total ±100 ms.
    let mulai = Instant::now();
    let tugas_a = tokio::spawn(ambil_data("produk", 100));
    let tugas_b = tokio::spawn(ambil_data("stok", 100));
    let (a, b) = (tugas_a.await, tugas_b.await);
    println!("{a:?}, {b:?}: {:?} (bersamaan)", mulai.elapsed());

    // Pekerjaan berat untuk CPU jangan dijalankan langsung di tugas async;
    // pindahkan ke thread khusus dengan spawn_blocking.
    let hasil = tokio::task::spawn_blocking(hitung_berat).await;
    println!("hasil berat: {hasil:?}");

    // Arc: satu data dimiliki bersama oleh banyak tugas.
    // Mutex: hanya satu yang boleh mengubah pada satu waktu.
    let terjual = Arc::new(Mutex::new(0));
    let mut tugas = Vec::new();
    for kasir in 1..=3 {
        let terjual = Arc::clone(&terjual);
        tugas.push(tokio::spawn(async move {
            for _ in 0..10 {
                // Kunci dilepas otomatis di akhir pernyataan ini.
                *terjual.lock().unwrap() += 1;
            }
            kasir
        }));
    }
    for t in tugas {
        let kasir = t.await.unwrap();
        println!("kasir {kasir} selesai");
    }
    println!("total terjual: {}", terjual.lock().unwrap());

    // MutexGuard tidak boleh dibawa melewati .await, karena bukan Send.
    // Ambil kunci di dalam blok sendiri: kunci dilepas di akhir blok,
    // baru kemudian .await.
    let catatan = Arc::new(Mutex::new(Vec::new()));
    let pencatat = {
        let catatan = Arc::clone(&catatan);
        tokio::spawn(async move {
            {
                let mut isi = catatan.lock().unwrap();
                isi.push("mulai");
            } // kunci dilepas di sini
            tokio::time::sleep(Duration::from_millis(10)).await;
            catatan.lock().unwrap().push("selesai");
        })
    };
    pencatat.await.unwrap();
    println!("catatan: {:?}", catatan.lock().unwrap());
}
