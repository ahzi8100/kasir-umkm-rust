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
#[tokio::main]
async fn main() {
    // Berurutan: total ±200 ms.
    let a = ambil_data("produk", 100).await;
    let b = ambil_data("stok", 100).await;

    // Bersamaan dengan tokio::spawn: total ±100 ms.
    let tugas_a = tokio::spawn(ambil_data("produk", 100));
    let tugas_b = tokio::spawn(ambil_data("stok", 100));
    let (a, b) = (tugas_a.await, tugas_b.await);
    // ...
}
```

`tokio::spawn` memulai future sebagai **tugas** (*task*) tersendiri yang langsung
berjalan di latar. Hasilnya sebuah *handle*; `.await` pada handle menunggu tugas
itu selesai. Hasilnya `Result`, karena tugas bisa panic.

`tokio::join!(a, b)` menjalankan beberapa future bersamaan tanpa membuat tugas
baru. Cocok jika semuanya ditunggu di tempat yang sama.

## `async move`: tugas membawa datanya sendiri

Tugas yang di-spawn berjalan sendiri, dan bisa hidup lebih lama dari fungsi yang
memulainya. Akibatnya, tugas tidak boleh *meminjam* variabel milik fungsi itu.
Coba tulis tanpa `move`:

```rust
let terjual = Arc::new(Mutex::new(0));
let tugas = tokio::spawn(async {
    *terjual.lock().unwrap() += 1;
});
```

Compiler menolak:

```text
error[E0373]: async block may outlive the current function, but it borrows `terjual`, which is owned by the current function
 --> src/main.rs:6:30
  |
6 |     let tugas = tokio::spawn(async {
  |                              ^^^^^ may outlive borrowed value `terjual`
7 |         *terjual.lock().unwrap() += 1;
  |          ------- `terjual` is borrowed here
  |
  = note: async blocks are not executed immediately and must either take a reference or ownership of outside variables they use
help: to force the async block to take ownership of `terjual` (and any other referenced variables), use the `move` keyword
  |
6 |     let tugas = tokio::spawn(async move {
  |                                    ++++
```

Ini aturan ownership dari bab [A4](A04-ownership.md): pinjaman tidak boleh hidup
lebih lama dari pemiliknya. `async move { ... }` memindahkan kepemilikan variabel
yang dipakai ke dalam blok, persis seperti closure `move` di bab
[A7](A07-koleksi-dan-iterator.md). Tugas itu kini pemilik datanya sendiri.

Jika data yang sama masih dibutuhkan di luar tugas, clone dulu `Arc`-nya, lalu
pindahkan clone itu. Pola ini ada di contoh `Arc` dan `Mutex` di bawah:

```rust
let terjual = Arc::clone(&terjual); // clone untuk tugas ini
tugas.push(tokio::spawn(async move { // clone itu pindah ke dalam tugas
```

Syarat ini tertulis di tanda tangan `tokio::spawn`, yang memakai `where` dari bab
[A8](A08-trait-dan-generic.md): `F: Future + Send + 'static`. `'static` berarti
"tidak meminjam data yang bisa hilang lebih dulu". Data yang dimiliki sendiri
dan literal teks seperti `"produk"` memenuhi syarat itu, karena literal ada
selama program berjalan.

## `Send`: aman dipindahkan ke thread lain

Runtime tokio menjalankan tugas di beberapa thread. Setiap kali sebuah tugas
berhenti di `.await`, ia bisa dilanjutkan oleh thread yang berbeda. Karena itu
semua yang dipegang tugas melewati `.await` harus aman dipindahkan antarthread.
Tipe yang aman disebut **`Send`**.

Hampir semua tipe otomatis `Send`: angka, `String`, `Vec`, `Arc<Mutex<T>>`, dan
`PgPool`. Anda tidak perlu menulis apa pun. Pengecualian yang paling sering
ditemui:

- **`Rc`**, saudara `Arc` yang penghitungnya tidak atomik. Pakai `Arc` untuk
  data yang dibagi antartugas.
- **`std::sync::MutexGuard`**, tanda sedang memegang kunci. Kunci harus dilepas
  oleh thread yang menguncinya.

Jika guard dipegang melewati `.await` di dalam tugas yang di-spawn:

```rust
let tugas = tokio::spawn(async move {
    let mut jumlah = terjual.lock().unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
    *jumlah += 1;
});
```

compiler menolak dengan pesan yang panjang. Bagian pentingnya:

```text
error: future cannot be sent between threads safely
  |
  = help: within `{async block@src/main.rs:7:30: 7:40}`, the trait `Send` is not implemented for `std::sync::MutexGuard<'_, i32>`
note: future is not `Send` as this value is used across an await
  |
8 |         let mut jumlah = terjual.lock().unwrap();
  |             ---------- has type `std::sync::MutexGuard<'_, i32>` which is not `Send`
9 |         tokio::time::sleep(Duration::from_millis(10)).await;
  |                                                       ^^^^^ await occurs here, with `mut jumlah` maybe used later
note: required by a bound in `tokio::spawn`
  |
  |         F: Future + Send + 'static,
  |                     ^^^^ required by this bound in `spawn`
```

Baca dari bawah: `spawn` mensyaratkan `Send`; future ini tidak `Send` karena
`jumlah` (sebuah `MutexGuard`) masih dipegang saat `.await`. Perbaikannya:
lepaskan kunci sebelum `.await`, dengan menaruh pemakaian kunci di blok sendiri.

```rust
// latihan-rust/examples/a11_async.rs
#[tokio::main]
async fn main() {
    // ...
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
```

Handler axum juga harus menghasilkan future yang `Send`, karena axum menjalankan
setiap request sebagai tugas tokio. Jadi kesalahan yang sama muncul jika guard
dipegang melewati `.await` di dalam handler.

Pasangannya adalah **`Sync`**: tipe yang aman dipakai *bersama* dari banyak
thread lewat `&T`. `Mutex<T>` membuat isinya aman dibagi, itulah sebabnya
`Arc<Mutex<T>>` menjadi pola umum.

## Pekerjaan berat: `spawn_blocking`

```rust
// latihan-rust/examples/a11_async.rs
#[tokio::main]
async fn main() {
    // ...
    // Pekerjaan berat untuk CPU jangan dijalankan langsung di tugas async;
    // pindahkan ke thread khusus dengan spawn_blocking.
    let hasil = tokio::task::spawn_blocking(hitung_berat).await;
    // ...
}
```

Async hanya membantu saat *menunggu*. Pekerjaan yang membuat CPU sibuk terus,
misalnya hash password, tidak pernah "menunggu", jadi tidak pernah memberi giliran
ke tugas lain. Selama itu, request lain di thread yang sama ikut tertahan.
`spawn_blocking` memindahkannya ke kumpulan thread khusus.

## Berbagi data: `Arc` dan `Mutex`

```rust
// latihan-rust/examples/a11_async.rs
#[tokio::main]
async fn main() {
    // ...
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
    // ...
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
semuanya selagi memegang kunci, lepaskan, baru `.await`. Alasannya sudah
dibahas di bagian `Send` di atas.

## Di proyek kasir

- `src/main.rs`: `#[tokio::main] async fn main()`; `axum::serve` menjalankan
  server yang melayani setiap koneksi sebagai tugas tokio.
- Setiap handler dan fungsi service adalah `async fn`; setiap query database
  diakhiri `.await`. Future handler harus `Send`, sehingga `PgPool`,
  `AppState`, dan semua yang dipegang melewati `.await` di handler juga `Send`.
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
- Tugas yang di-spawn harus memiliki datanya sendiri: `async move`, dan clone
  `Arc` sebelum di-spawn.
- Yang dipegang melewati `.await` harus `Send`; `MutexGuard` dan `Rc` tidak.
- Pekerjaan berat untuk CPU masuk `spawn_blocking`.
- `Arc` untuk kepemilikan bersama, `Mutex` untuk mengubah bergantian; jangan
  memegang kunci melewati `.await`.

## Cek pemahaman

1. Apa yang terjadi jika Anda menulis `ambil_data("produk", 100);` tanpa
   `.await`?

<details>
<summary>Jawaban</summary>

Tidak ada yang berjalan. Memanggil `async fn` hanya membuat future; isinya baru
dijalankan saat future itu di-`.await` (atau di-spawn). Compiler memberi
peringatan ``unused implementer of `Future` that must be used`` dengan catatan
``futures do nothing unless you `.await` or poll them``.

</details>

2. Berapa lama kira-kira kode berikut berjalan, dan mengapa?

   ```rust
   let a = ambil_data("produk", 100).await;
   let b = ambil_data("stok", 100).await;
   ```

<details>
<summary>Jawaban</summary>

Sekitar 200 ms. `.await` pertama menunggu sampai selesai sebelum baris kedua
dimulai, jadi keduanya berurutan. Agar sekitar 100 ms, jalankan bersamaan
dengan `tokio::spawn` atau `tokio::join!`.

</details>

3. Mengapa `tokio::spawn(async { ... })` yang memakai variabel `terjual` dari
   luar ditolak, dan bagaimana memperbaikinya jika `terjual` masih dipakai
   sesudahnya?

<details>
<summary>Jawaban</summary>

Tugas bisa hidup lebih lama dari fungsi pemiliknya, jadi tidak boleh meminjam
`terjual` (`E0373`). Buat clone `Arc` khusus untuk tugas itu, lalu pindahkan
dengan `async move`:

```rust
let untuk_tugas = Arc::clone(&terjual);
tokio::spawn(async move {
    *untuk_tugas.lock().unwrap() += 1;
});
```

</details>

4. Pesan `future cannot be sent between threads safely` menyebut `MutexGuard`.
   Apa artinya, dan bagaimana memperbaikinya?

<details>
<summary>Jawaban</summary>

Sebuah `MutexGuard` masih dipegang saat `.await`. Tugas bisa dilanjutkan di
thread lain setelah `.await`, sedangkan guard tidak boleh berpindah thread
(bukan `Send`). Selesaikan pekerjaan dengan kunci di blok sendiri atau di fungsi
biasa (bukan `async`), sehingga guard sudah dibuang sebelum `.await`.

</details>

5. Mengapa hash password argon2 dijalankan di `spawn_blocking`, padahal
   fungsinya tidak menunggu apa pun?

<details>
<summary>Jawaban</summary>

Justru karena tidak pernah menunggu. Kode async memberi giliran ke tugas lain
hanya saat `.await`. Argon2 membuat CPU sibuk ratusan milidetik tanpa `.await`,
sehingga request lain di thread itu ikut tertahan. `spawn_blocking`
memindahkannya ke thread khusus untuk pekerjaan berat.

</details>
