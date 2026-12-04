# A7 — Koleksi dan iterator

**Tujuan:** menyimpan banyak nilai dengan `Vec` dan `HashMap`, lalu mengolahnya
dengan closure dan iterator. Iterator membuat perhitungan seperti total
keranjang atau daftar stok menipis menjadi satu rangkaian langkah yang mudah
dibaca, tanpa variabel penampung dan indeks manual.

Contoh: `latihan-rust/examples/a07_iterator.rs`
(`cargo run --example a07_iterator`).

## `Vec`

```rust
// latihan-rust/examples/a07_iterator.rs
fn main() {
    // Vec: daftar yang bisa bertambah.
    let mut harga: Vec<i64> = Vec::new();
    harga.push(3_500);
    harga.push(4_000);
    harga.push(12_000);
    println!("{harga:?}, ada {}, pertama {:?}", harga.len(), harga.first());

    // Makro vec! untuk isi awal.
    let stok = vec![("Teh", 12), ("Gula", 2), ("Kopi", 5)];
    // ...
}
```

- `Vec<T>` seperti array (bab [A2](A02-variabel-dan-tipe.md)), tetapi bisa
  bertambah dan berkurang.
- `harga[0]` panic jika indeksnya di luar batas. `harga.first()` dan
  `harga.get(9)` mengembalikan `Option`, jadi lebih aman.
- `&Vec<T>` bisa dipinjamkan sebagai slice `&[T]`. Karena itu parameter fungsi
  biasanya ditulis `&[T]`.

## Closure

```rust
// latihan-rust/examples/a07_iterator.rs
fn main() {
    // ...
    // Closure: fungsi tanpa nama yang bisa memakai variabel di sekitarnya.
    let batas = 5;
    let menipis = |s: i32| s <= batas;
    println!("2 menipis? {}", menipis(2));
    // ...
}
```

`|parameter| ekspresi` adalah closure. Bedanya dengan fungsi biasa: closure bisa
"menangkap" variabel di sekitarnya, seperti `batas` di atas. Tipe parameter
sering bisa ditebak compiler, jadi `|s| s <= batas` juga sah jika konteksnya
jelas.

Bentuk lain yang akan sering Anda temui:

- `|_| ...`: ada satu parameter, tetapi nilainya diabaikan. Contohnya
  `.map_err(|_| ...)` di bab [A6](A06-error.md).
- `|| ...`: tanpa parameter sama sekali, misalnya `.with_context(|| ...)`.
- Isi yang lebih dari satu ekspresi ditulis dalam blok:
  `|h| { let pajak = h * 11 / 100; h + pajak }`.
- `move |...| ...`: biasanya closure hanya *meminjam* variabel yang
  ditangkapnya. Dengan `move`, nilainya dipindahkan ke dalam closure (bab
  [A4](A04-ownership.md)), sehingga closure menjadi pemiliknya. Ini diperlukan
  jika closure dipakai lebih lama dari variabel aslinya, misalnya dijalankan di
  thread lain dengan `std::thread::spawn(move || ...)`. `async move` di bab
  [A11](A11-async-dan-konkurensi.md) memakai gagasan yang sama.

## Iterator

```rust
// latihan-rust/examples/a07_iterator.rs
fn main() {
    // ...
    let total: i64 = harga.iter().sum();
    let dengan_pajak: Vec<i64> = harga.iter().map(|h| h + h * 11 / 100).collect();
    let nama_menipis: Vec<&str> = stok
        .iter()
        .filter(|(_, s)| menipis(*s))
        .map(|(nama, _)| *nama)
        .collect();
    // ...
}
```

Bacalah dari atas ke bawah seperti resep:

1. `.iter()`: ambil setiap elemen (sebagai pinjaman).
2. `.filter(...)`: buang yang tidak memenuhi syarat.
3. `.map(...)`: ubah setiap elemen menjadi bentuk lain.
4. `.collect()` atau `.sum()`: kumpulkan hasilnya.

| Method | Fungsi |
| --- | --- |
| `map` | ubah setiap elemen |
| `filter` | simpan elemen yang memenuhi syarat |
| `sum`, `count`, `max`, `min` | hitung satu nilai dari semua elemen |
| `collect` | kumpulkan menjadi `Vec`, `HashMap`, `String`, dan lainnya |
| `any`, `all` | apakah ada / semua elemen memenuhi syarat |
| `enumerate` | pasangkan dengan nomor urut |
| `find` | elemen pertama yang memenuhi syarat (`Option`) |

Iterator bersifat **malas** (*lazy*): `map` dan `filter` tidak mengerjakan apa
pun sampai ada yang meminta hasil (`sum`, `collect`, atau `for`). Karena itu
rangkaian panjang tetap efisien; tidak ada `Vec` sementara di antara langkahnya.

`collect` perlu tahu tipe tujuannya, jadi tulis tipe variabelnya
(`let x: Vec<i64> = ...`) atau pakai `collect::<Vec<_>>()`.

## `HashMap`

```rust
// latihan-rust/examples/a07_iterator.rs
fn main() {
    // ...
    let mut omzet: HashMap<&str, i64> = HashMap::new();
    for (metode, nilai) in [("tunai", 20_000), ("qris", 14_000), ("tunai", 15_000)] {
        *omzet.entry(metode).or_insert(0) += nilai;
    }
    println!("omzet tunai: {:?}", omzet.get("tunai"));
    // ...
}
```

- `HashMap<K, V>` menyimpan pasangan kunci → nilai. Urutannya tidak tentu; jika
  urutan penting, pakai `BTreeMap`, yang terurut menurut kunci.
- `entry(kunci).or_insert(awal)` mengambil nilai untuk kunci itu, atau
  memasukkan nilai awal jika belum ada. Hasilnya `&mut V`, jadi bisa langsung
  ditambah dengan `*... += nilai`.
- `get` mengembalikan `Option<&V>`.

## Di proyek kasir

- `src/models/keranjang.rs`, `jumlah_barang`:
  `self.baris.iter().map(|b| i64::from(b.item.jumlah)).sum()`.
- `src/routes/dasbor.rs`, fungsi `buat_batang`: `max()` untuk omzet tertinggi,
  lalu `map(...).collect()` menjadi batang grafik.
- `src/services/laporan.rs`, fungsi `per_hari`: hasil SQL dimasukkan ke
  `BTreeMap<NaiveDate, ...>`, lalu setiap tanggal di periode diambil dari map itu
  (hari tanpa transaksi bernilai nol).
- `src/services/laporan.rs`, fungsi `per_kategori`: `try_fold`, seperti `sum` tetapi
  berhenti jika ada overflow (`checked_add` mengembalikan `None`).
- `src/services/batas_login.rs`: `HashMap<String, Vec<DateTime<Utc>>>` mencatat
  waktu percobaan login per username, dengan `entry(...).or_default()` dan
  `Vec::retain`.

## Latihan

Di `latihan-rust/src/latihan/a07.rs`, lalu `cargo test a07`:

1. `total_keranjang(item)`: `map` lalu `sum`, tanpa `for`.
2. `stok_menipis(produk, batas)`: `filter`, `map`, `collect`.
3. `hitung_metode(metode)`: `HashMap` dengan `entry(...).or_insert(0)`.

## Ringkasan

- `Vec<T>` untuk daftar; terima `&[T]` di parameter fungsi.
- Closure `|x| ...` adalah fungsi kecil yang bisa memakai variabel di sekitarnya.
- Iterator: `iter` → `filter`/`map` → `sum`/`collect`; malas sampai diminta hasil.
- `HashMap` untuk kunci → nilai; `entry(...).or_insert(...)` untuk menghitung.
- `BTreeMap` jika urutan kunci penting.

## Cek pemahaman

1. Mengapa parameter fungsi lebih baik ditulis `&[i64]` daripada `&Vec<i64>`?

<details>
<summary>Jawaban</summary>

`&[i64]` (slice) menerima pinjaman `Vec`, array, maupun potongan keduanya. `&Vec<i64>` hanya menerima `Vec`. Ini mirip alasan memakai `&str` alih-alih `&String`.

</details>

2. Apa bedanya `harga[9]` dan `harga.get(9)` jika `harga` hanya berisi 3 elemen?

<details>
<summary>Jawaban</summary>

`harga[9]` membuat panic karena indeks di luar batas. `harga.get(9)` mengembalikan `None`, sehingga bisa ditangani dengan aman.

</details>

3. Apa hasil kode ini?

   ```rust
   let hasil: Vec<i64> = [1, 2, 3, 4].iter().filter(|x| **x % 2 == 0).map(|x| x * 10).collect();
   ```

<details>
<summary>Jawaban</summary>

`[20, 40]`. `filter` menyisakan angka genap (2 dan 4), `map` mengalikannya dengan 10, dan `collect` mengumpulkan hasilnya ke dalam `Vec`.

</details>

4. Mengapa `harga.iter().map(|h| h * 2);` tanpa `collect` atau `sum` tidak melakukan apa-apa?

<details>
<summary>Jawaban</summary>

Iterator bersifat malas (*lazy*): `map` hanya menyiapkan langkahnya. Perhitungan baru berjalan saat ada yang meminta hasil, misalnya `collect`, `sum`, atau perulangan `for`. Compiler memberi peringatan jika iterator seperti ini tidak dipakai.

</details>

5. Bagaimana menghitung omzet per metode bayar dengan `HashMap` dalam satu perulangan?

<details>
<summary>Jawaban</summary>

Pakai `entry`:

```rust
*omzet.entry(metode).or_insert(0) += nilai;
```

`entry(...).or_insert(0)` mengambil nilai milik kunci itu, atau membuat `0` jika kuncinya belum ada, lalu nilainya ditambah.

</details>
