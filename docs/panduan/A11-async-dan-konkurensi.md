# A11 — Async dan konkurensi

**Tujuan:** memahami bagaimana satu server bisa melayani banyak request
sekaligus. Bab ini membahas `async`/`await` dengan tokio, menjalankan tugas
bersamaan dengan `spawn`, memindahkan pekerjaan berat dengan `spawn_blocking`,
dan berbagi data antartugas dengan `Arc` dan `Mutex`.

Contoh: `latihan-rust/examples/a11_async.rs` (`cargo run --example a11_async`).

## Mengapa async

Sebagian besar waktu sebuah request web dihabiskan untuk **menunggu**: menunggu
database, menunggu jaringan. Analogi: satu kasir yang melayani beberapa pembeli
sekaligus. Sambil menunggu printer struk pembeli pertama, kasir sudah memindai
barang pembeli kedua. Kasir itu tidak berdiri diam menunggu printer.

Dengan async, satu thread bisa mengurus ribuan request: setiap kali sebuah request
menunggu, thread pindah ke request lain.

## `async` dan `await`

```rust
// latihan-rust/examples/a11_async.rs
/// Fungsi async: memanggilnya menghasilkan "future" yang belum berjalan;
/// `.await` menjalankannya sampai selesai.
async fn ambil_data(nama: &str, ms: u64) -> String {
    // Selama menunggu, thread bebas mengerjakan tugas lain.
    tokio::time::sleep(Duration::from_millis(ms)).await;
    format!("data {nama}")
}
```

- `async fn` mengembalikan **future**: janji atas hasil yang akan datang.
  Memanggilnya saja belum menjalankan apa pun.
- `.await` berarti "jalankan future ini; jika harus menunggu, persilakan tugas
  lain berjalan dulu".
- Rust tidak menyertakan mesin penjalan future. Kita memakai **tokio**, crate
  *runtime* async yang paling umum.

```rust
// latihan-rust/examples/a11_async.rs
/// #[tokio::main] menyalakan runtime tokio lalu menjalankan main yang async.
#[tokio::main]
async fn main() {
```

## Bersamaan dengan `tokio::spawn`

```rust
// latihan-rust/examples/a11_async.rs
    // Berurutan: total ±200 ms.
    let a = ambil_data("produk", 100).await;
    let b = ambil_data("stok", 100).await;

    // Bersamaan dengan tokio::spawn: total ±100 ms.
    let tugas_a = tokio::spawn(ambil_data("produk", 100));
    let tugas_b = tokio::spawn(ambil_data("stok", 100));
    let (a, b) = (tugas_a.await, tugas_b.await);
```

`tokio::spawn` memulai future sebagai **tugas** (*task*) tersendiri yang langsung
berjalan di latar. Hasilnya sebuah *handle*; `.await` pada handle menunggu tugas
itu selesai. Hasilnya `Result`, karena tugas bisa panic.

Tugas yang di-spawn bisa hidup lebih lama dari fungsi yang memulainya, jadi
datanya harus dimiliki sendiri. Karena itu sering ada `async move { ... }` atau
data yang di-clone sebelum di-spawn.

`tokio::join!(a, b)` menjalankan beberapa future bersamaan tanpa membuat tugas
baru. Cocok jika semuanya ditunggu di tempat yang sama.

## Pekerjaan berat: `spawn_blocking`

```rust
// latihan-rust/examples/a11_async.rs
    // Pekerjaan berat untuk CPU jangan dijalankan langsung di tugas async;
    // pindahkan ke thread khusus dengan spawn_blocking.
    let hasil = tokio::task::spawn_blocking(hitung_berat).await;
```

Async hanya membantu saat *menunggu*. Pekerjaan yang membuat CPU sibuk terus,
misalnya hash password, tidak pernah "menunggu", jadi tidak pernah memberi giliran
ke tugas lain. Selama itu, request lain di thread yang sama ikut tertahan.
`spawn_blocking` memindahkannya ke kumpulan thread khusus.

## Berbagi data: `Arc` dan `Mutex`

```rust
// latihan-rust/examples/a11_async.rs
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
```

- Aturan ownership mengatakan satu nilai hanya punya satu pemilik. Untuk data yang
  dipakai banyak tugas, **`Arc`** (*Atomically Reference Counted*) menghitung
  jumlah pemiliknya. `Arc::clone` hanya menambah hitungan, tanpa menyalin isi.
  Data dibuang saat pemilik terakhir selesai.
- `Arc` hanya memberi akses baca. Untuk mengubah, data dibungkus **`Mutex`**
  (*mutual exclusion*): `lock()` menunggu sampai tidak ada yang memegang kunci,
  lalu memberikan akses ubah. Kunci dilepas otomatis saat hasil `lock()`
  (sebuah `MutexGuard`) dibuang.
- Compiler menolak berbagi data yang bisa diubah tanpa pengaman seperti ini.
  Data race tidak bisa terjadi di kode Rust yang lolos kompilasi; ini sering
  disebut *fearless concurrency*.

Satu peringatan: jangan memegang `std::sync::Mutex` melewati `.await`. Kerjakan
semuanya selagi memegang kunci, lepaskan, baru `.await`.

## Di proyek kasir

- `src/main.rs`: `#[tokio::main] async fn main()`; `axum::serve` menjalankan
  server yang melayani setiap koneksi sebagai tugas tokio.
- Setiap handler dan fungsi service adalah `async fn`; setiap query database
  diakhiri `.await`.
- `src/main.rs`: `tokio::spawn(bersihkan_berkala(state.clone()))`, tugas latar
  yang membersihkan sesi kedaluwarsa dan catatan login gagal setiap jam.
- `src/services/auth.rs`: hash dan verifikasi argon2 dijalankan di
  `tokio::task::spawn_blocking`, karena argon2 sengaja berat untuk CPU.
- `src/state.rs`: `AppState` berisi `Arc<Config>` dan `Arc<BatasLogin>`. axum
  meng-clone state untuk setiap request; berkat `Arc`, clone itu murah dan semua
  request melihat objek yang sama.
- `src/services/batas_login.rs`: `Mutex<HashMap<...>>` untuk catatan percobaan
  login. Pemeriksaan dan pencatatan dilakukan dalam satu kali mengunci, dan tidak
  ada `.await` selama kunci dipegang. Penjelasannya ada di
  [B7](B07-keamanan.md).
- `tests/transaksi.rs` dan `tests/riwayat.rs`: `tokio::join!` mengirim dua
  pembayaran atau dua pembatalan bersamaan untuk membuktikan hanya satu yang
  berhasil. Penguncian `FOR UPDATE` di database ([B5](B05-kasir.md)) adalah
  "Mutex" di sisi PostgreSQL.

## Latihan

Di `latihan-rust/src/latihan/a11.rs`, lalu `cargo test a11`:

1. `omzet_bersamaan(toko)`: `tokio::spawn` untuk setiap toko, lalu `.await`
   semuanya. Tesnya memeriksa waktunya cukup sekitar 50 ms, bukan 250 ms.
2. `hitung_bersama(jumlah_thread, per_thread)`: `std::thread::spawn` dengan
   `Arc<Mutex<usize>>`.
3. `berat_di_latar(n)`: `tokio::task::spawn_blocking`.

## Ringkasan

- Async membuat satu thread bisa melayani banyak tugas yang sedang menunggu.
- `async fn` menghasilkan future; `.await` menjalankannya. tokio adalah
  runtime-nya.
- `tokio::spawn` menjalankan tugas bersamaan; `tokio::join!` menunggu beberapa
  future sekaligus.
- Pekerjaan berat untuk CPU masuk `spawn_blocking`.
- `Arc` untuk kepemilikan bersama, `Mutex` untuk mengubah bergantian; jangan
  memegang kunci melewati `.await`.
