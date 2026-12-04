# A8 — Trait dan generic

**Tujuan:** memahami **trait**, cara Rust menyatakan kemampuan bersama, dan
**generic**, cara menulis satu kode untuk banyak tipe. Keduanya ada di mana-mana
dalam proyek kasir: `Display` untuk menampilkan nilai, `derive` untuk
implementasi otomatis, dan extractor axum yang sebenarnya adalah implementasi
trait.

Contoh: `latihan-rust/examples/a08_trait.rs` (`cargo run --example a08_trait`).

## Trait: daftar kemampuan

```rust
// latihan-rust/examples/a08_trait.rs
/// Trait: daftar kemampuan yang bisa dimiliki banyak tipe.
trait Ringkasan {
    fn ringkas(&self) -> String;

    /// Method dengan isi bawaan; tipe boleh menimpanya.
    fn cetak(&self) {
        println!("» {}", self.ringkas());
    }
}

impl Ringkasan for Produk {
    fn ringkas(&self) -> String {
        format!("{} ({})", self.nama, self.harga)
    }
}

impl Ringkasan for Transaksi {
    fn ringkas(&self) -> String {
        format!("{} total {}", self.nomor, self.total)
    }
}
```

Trait seperti kontrak: "tipe apa pun yang ingin punya kemampuan `Ringkasan`
harus menyediakan method `ringkas`". `Produk` dan `Transaksi` tidak punya
hubungan lain, tetapi keduanya kini bisa diperlakukan sama.

## `impl Trait` sebagai parameter

```rust
// latihan-rust/examples/a08_trait.rs
/// impl Trait: "tipe apa pun yang punya kemampuan Ringkasan".
fn tampilkan(benda: &impl Ringkasan) {
    benda.cetak();
}

fn main() {
    // ...
    tampilkan(&teh);
    tampilkan(&trx);
    // ...
}
```

`&impl Ringkasan` berarti "pinjaman atas tipe apa pun yang mengimplementasikan
`Ringkasan`". `impl Trait` juga bisa dipakai sebagai tipe nilai kembali, misalnya
`-> impl Iterator<Item = NaiveDate>` (lihat [B6](B06-laporan.md)).

## `derive`

```rust
// latihan-rust/examples/a08_trait.rs
/// derive meminta compiler menulis implementasi trait umum secara otomatis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Peran {
    Kasir,
    Pemilik,
}
```

| Trait | Kemampuan |
| --- | --- |
| `Debug` | dicetak dengan `{:?}` |
| `Clone` | `.clone()` |
| `Copy` | disalin otomatis alih-alih dipindahkan (hanya untuk tipe kecil) |
| `PartialEq`, `Eq` | dibandingkan dengan `==` |
| `PartialOrd`, `Ord` | dibandingkan dengan `<`, `>`, diurutkan |
| `Default` | nilai bawaan lewat `Default::default()` |

Crate lain juga menyediakan derive: `serde::Deserialize` untuk membaca form,
`sqlx::FromRow` untuk membaca baris database, dan `askama::Template` untuk
template HTML.

## `Display`

```rust
// latihan-rust/examples/a08_trait.rs
/// Display menentukan tampilan untuk pengguna ({}); Debug untuk programmer ({:?}).
impl fmt::Display for Peran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let teks = match self {
            Peran::Kasir => "Kasir",
            Peran::Pemilik => "Pemilik",
        };
        write!(f, "{teks}")
    }
}
```

`Display` tidak bisa di-derive, karena hanya Anda yang tahu tampilan yang
diinginkan. Setelah diimplementasikan, nilai bisa dipakai di `println!("{}")`,
`format!`, dan `.to_string()`.

## Generic

```rust
// latihan-rust/examples/a08_trait.rs
/// Generic: satu fungsi untuk banyak tipe, dengan syarat (trait bound).
fn termurah<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a <= b { a } else { b }
}

fn main() {
    // ...
    println!("termurah: {}", termurah(5_000, 3_500));
    println!("termurah: {}", termurah(2.5, 1.5));
}
```

- `T` adalah tipe yang belum ditentukan; diisi saat fungsi dipanggil (`i32`,
  lalu `f64`).
- `T: PartialOrd + Copy` adalah *trait bound*: syarat yang harus dipenuhi `T`.
  Tanpa `PartialOrd`, `a <= b` tidak bisa dikompilasi, karena tidak semua tipe
  bisa dibandingkan.
- Compiler membuat salinan fungsi untuk setiap tipe yang dipakai
  (*monomorphization*), jadi generic tidak memperlambat program.

Struct juga bisa generic: `Vec<T>`, `Option<T>`, dan `Halaman<T>` di proyek ini.

## Trait bound: syarat untuk `T`

Apa jadinya jika syaratnya tidak ditulis? Coba ubah tanda tangan `termurah`
menjadi `fn termurah<T>(a: T, b: T) -> T`. Compiler menolak:

```text
error[E0369]: binary operation `<=` cannot be applied to type `T`
 --> src/main.rs:2:10
  |
2 |     if a <= b { a } else { b }
  |        - ^^ - T
  |        |
  |        T
  |
help: consider restricting type parameter `T` with trait `PartialOrd`
  |
1 | fn termurah<T: std::cmp::PartialOrd>(a: T, b: T) -> T {
  |              ++++++++++++++++++++++
```

Di dalam fungsi generic, compiler hanya mengizinkan apa yang dijanjikan oleh
syaratnya. `T` tanpa syarat bisa berupa tipe apa saja, termasuk tipe yang tidak
bisa dibandingkan, jadi `a <= b` ditolak. Saran `help:` menambahkan syarat
`PartialOrd`. Begitu syarat itu ada, compiler juga memeriksa setiap pemanggil:
`termurah(5_000, 3_500)` boleh karena `i32` punya `PartialOrd`, sedangkan
`termurah(teh, kopi)` dengan `Produk` ditolak.

Ada tiga cara menulis syarat yang sama. Pilih yang paling mudah dibaca.

```rust
// latihan-rust/examples/a08_trait.rs
/// Bentuk panjang dari `fn tampilkan(benda: &impl Ringkasan)`: parameter
/// generic `T` dengan syarat `T: Ringkasan`. Artinya sama persis.
fn tampilkan_generic<T: Ringkasan>(benda: &T) {
    benda.cetak();
}

/// `where` memindahkan syarat ke bawah tanda tangan, agar tetap mudah dibaca
/// saat syaratnya banyak. Di sini T wajib punya Display ({}) dan Debug ({:?}).
fn label<T>(nilai: T) -> String
where
    T: fmt::Display + fmt::Debug,
{
    format!("{nilai} / {nilai:?}")
}

/// Generic untuk koleksi: semua isi `daftar` bertipe T yang sama.
fn cetak_semua<T>(daftar: &[T])
where
    T: Ringkasan,
{
    for benda in daftar {
        benda.cetak();
    }
}
```

| Bentuk | Contoh | Kapan dipakai |
| --- | --- | --- |
| `impl Trait` | `fn tampilkan(benda: &impl Ringkasan)` | satu parameter, syarat pendek |
| `<T: Trait>` | `fn termurah<T: PartialOrd + Copy>(a: T, b: T)` | beberapa parameter harus bertipe **sama** |
| `where` | `fn label<T>(nilai: T) -> String where T: ...` | syarat panjang atau banyak |

- `+` menggabungkan beberapa syarat: `T` harus punya semuanya.
- `<T: Trait>` dan `where` berbeda dari `impl Trait` dalam satu hal: nama `T`
  bisa dipakai lagi. Di `termurah`, `a` dan `b` sama-sama `T`, jadi
  `termurah(5_000, 2.5)` (satu `i32`, satu `f64`) ditolak.
- Anda akan sering **membaca** `where` di dokumentasi crate, walaupun jarang
  menulisnya sendiri. Contohnya tanda tangan `tokio::spawn`:

  ```rust
  pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
  where
      F: Future + Send + 'static,
      F::Output: Send + 'static,
  ```

  Bacanya: "`spawn` menerima `F` apa saja, asalkan `F` adalah future, aman
  dipindahkan ke thread lain (`Send`), dan tidak meminjam data sementara
  (`'static`)". Arti `Send` dan `'static` dibahas di bab
  [A11](A11-async-dan-konkurensi.md).

## Di proyek kasir

- `src/models/transaksi.rs`: `impl fmt::Display for MetodeBayar` (tampil "QRIS")
  dan `impl FromStr for MetodeBayar` (membaca "qris" dari form). Pola yang sama
  ada di `Peran` (`src/models/pengguna.rs`) dan `JenisMutasi`
  (`src/models/stok.rs`).
- `src/error.rs`: `impl IntoResponse for AppError`. Trait milik axum ini membuat
  `AppError` bisa dikembalikan handler.
- `src/auth/mod.rs`: `impl FromRequestParts<AppState> for PenggunaLogin`. Inilah
  yang membuat `PenggunaLogin` bisa ditulis sebagai parameter handler (sebuah
  *extractor*). Penjelasannya ada di [B2](B02-login.md).
- `src/models/mod.rs`: `pub struct Halaman<T>`, satu struct paginasi untuk
  produk, mutasi, dan transaksi.
- `src/views.rs`: filter template `rupiah<T: Borrow<i64>>` menerima `i64` maupun
  `&i64`.
- Derive di mana-mana: `#[derive(Debug, Clone, sqlx::FromRow)]` pada model,
  `#[derive(Deserialize)]` pada form, dan `#[derive(Template)]` pada halaman.

## Latihan

Di `latihan-rust/src/latihan/a08.rs`, lalu `cargo test a08`:

1. `impl fmt::Display for Rupiah`: tampil "Rp12.500" dengan titik ribuan.
2. Implementasikan trait `Diskon` untuk `DiskonPersen` dan `DiskonNominal`, lalu
   `total_setelah(subtotal, &impl Diskon)`.
3. `terbesar<T: PartialOrd + Copy>(daftar)`: fungsi generic yang mengembalikan
   `Option<T>`.

## Ringkasan

- Trait adalah daftar kemampuan; `impl Trait for Tipe` memberikannya.
- `&impl Trait` menerima tipe apa pun yang punya kemampuan itu.
- `derive` menulis implementasi trait umum otomatis; `Display` ditulis sendiri.
- Generic `<T: Syarat>` menulis satu kode untuk banyak tipe tanpa biaya
  kecepatan.
- Syarat bisa ditulis sebagai `impl Trait`, `<T: Trait>`, atau `where`; isinya
  sama, pilih yang paling mudah dibaca.
- Extractor dan respons axum bekerja lewat trait.

## Cek pemahaman

1. Apa bedanya `#[derive(Debug)]` dengan `impl fmt::Display for Peran { ... }`?
   Mengapa `Display` tidak bisa di-derive?

<details>
<summary>Jawaban</summary>

`derive` meminta compiler menulis implementasi otomatis, karena bentuk `Debug`
bisa ditebak (nama tipe dan isinya). `Display` adalah tampilan untuk pengguna,
misalnya "QRIS" atau "Rp12.500". Hanya Anda yang tahu tampilan yang diinginkan,
jadi harus ditulis sendiri.

</details>

2. `fn tampilkan(benda: &impl Ringkasan)` dan
   `fn tampilkan<T: Ringkasan>(benda: &T)`: apa bedanya?

<details>
<summary>Jawaban</summary>

Tidak ada beda arti; yang kedua bentuk panjang dari yang pertama. Bentuk panjang
berguna jika nama `T` perlu dipakai lagi, misalnya agar dua parameter harus
bertipe sama.

</details>

3. Mengapa `fn terbesar<T>(a: T, b: T) -> T { if a > b { a } else { b } }`
   ditolak compiler, dan apa perbaikannya?

<details>
<summary>Jawaban</summary>

Tanpa syarat, `T` bisa tipe apa saja, termasuk yang tidak bisa dibandingkan,
jadi `a > b` ditolak (`E0369`). Tambahkan syarat:
`fn terbesar<T: PartialOrd>(a: T, b: T) -> T`, atau dengan
`where T: PartialOrd`.

</details>

4. Tulis ulang `fn simpan<T: fmt::Display + Clone + Send>(nilai: T)` dengan
   `where`.

<details>
<summary>Jawaban</summary>

```rust
fn simpan<T>(nilai: T)
where
    T: fmt::Display + Clone + Send,
{
    // ...
}
```

</details>

5. Bagaimana `PenggunaLogin` bisa ditulis sebagai parameter handler axum,
   padahal axum tidak mengenal tipe itu?

<details>
<summary>Jawaban</summary>

Proyek kasir mengimplementasikan trait `FromRequestParts<AppState>` untuk
`PenggunaLogin` (`src/auth/mod.rs`). axum menerima parameter handler apa pun
yang punya kemampuan itu, lalu memanggil method trait-nya untuk membuat nilai
dari request.

</details>
