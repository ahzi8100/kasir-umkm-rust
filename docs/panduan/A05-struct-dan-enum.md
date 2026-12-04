# A5 — Struct dan enum

**Tujuan:** membuat tipe data sendiri. **Struct** mengelompokkan beberapa data
menjadi satu benda, misalnya produk atau item keranjang. **Enum** menyatakan
"salah satu dari beberapa kemungkinan", misalnya metode bayar. Bersama `match`
dan `Option`, keduanya adalah alat utama untuk memodelkan aturan bisnis di Rust.

Contoh: `latihan-rust/examples/a05_struct_enum.rs`
(`cargo run --example a05_struct_enum`).

## Struct

```rust
// latihan-rust/examples/a05_struct_enum.rs
/// Struct: beberapa data yang membentuk satu benda.
#[derive(Debug)]
struct ItemKeranjang {
    nama: String,
    harga: i64,
    jumlah: i64,
}
```

`#[derive(Debug)]` membuat struct bisa dicetak dengan `{:?}` untuk debugging.
Arti `derive` dijelaskan di bab [A8](A08-trait-dan-generic.md).

## `impl` dan method

```rust
// latihan-rust/examples/a05_struct_enum.rs
impl ItemKeranjang {
    /// Fungsi terkait (tanpa self), biasa dipakai sebagai konstruktor.
    fn baru(nama: &str, harga: i64) -> ItemKeranjang {
        ItemKeranjang {
            nama: nama.to_string(),
            harga,
            jumlah: 1,
        }
    }

    /// Method yang hanya membaca: &self.
    fn subtotal(&self) -> i64 {
        self.harga * self.jumlah
    }

    /// Method yang mengubah: &mut self.
    fn tambah(&mut self, jumlah: i64) {
        self.jumlah += jumlah;
    }
}
```

- Fungsi di dalam `impl` tanpa `self` dipanggil dengan `ItemKeranjang::baru(...)`.
  Rust tidak punya konstruktor khusus; nama `baru` (atau `new`) hanya kebiasaan.
- `harga,` adalah singkatan `harga: harga,` jika nama variabel sama dengan nama
  field.
- `&self` meminjam baca, `&mut self` meminjam ubah. Aturan ownership dari bab
  [A4](A04-ownership.md) berlaku persis sama.

```rust
// latihan-rust/examples/a05_struct_enum.rs
fn main() {
    let mut teh = ItemKeranjang::baru("Teh botol", 5_000);
    teh.tambah(2);
    println!("subtotal {}: {}", teh.nama, teh.subtotal());
    // ...
}
```

## Enum yang membawa data

```rust
// latihan-rust/examples/a05_struct_enum.rs
/// Enum: nilai yang berupa SALAH SATU dari beberapa varian.
/// Setiap varian boleh membawa data yang berbeda.
#[derive(Debug)]
enum Metode {
    Tunai { dibayar: i64 },
    Qris,
    Transfer(String),
}

fn kembalian(total: i64, metode: &Metode) -> i64 {
    match metode {
        Metode::Tunai { dibayar } => dibayar - total,
        Metode::Qris | Metode::Transfer(_) => 0,
    }
}
```

Enum Rust jauh lebih kuat dari enum di banyak bahasa lain. Varian `Tunai`
membawa `dibayar`, `Transfer` membawa nama bank, dan `Qris` tidak membawa apa-apa.
Tidak mungkin ada pembayaran QRIS yang punya `dibayar`, karena tipenya tidak
mengizinkan. Keadaan yang mustahil tidak bisa ditulis.

`match` membongkar setiap varian sekaligus mengambil datanya. Jika suatu hari
ditambah varian `Debit`, compiler menunjuk setiap `match` yang belum
menanganinya.

`if let` dipakai jika hanya satu varian yang penting:

```rust
// latihan-rust/examples/a05_struct_enum.rs
fn main() {
    // ...
    if let Metode::Transfer(bank) = &transfer {
        println!("transfer lewat {bank}");
    }
    // ...
}
```

## `Option`: pengganti null

Rust tidak punya `null`. Nilai yang mungkin tidak ada memakai enum dari pustaka
standar:

```rust
enum Option<T> {
    Some(T),
    None,
}
```

```rust
// latihan-rust/examples/a05_struct_enum.rs
/// Option: ada nilai (Some) atau tidak ada (None). Pengganti null.
// Versi singkatnya memakai iterator: `daftar.iter().find(|i| i.nama == nama)`
// (bab A7). Di sini ditulis panjang agar Some dan None terlihat jelas.
#[allow(clippy::manual_find)]
fn cari<'a>(daftar: &'a [ItemKeranjang], nama: &str) -> Option<&'a ItemKeranjang> {
    for item in daftar {
        if item.nama == nama {
            return Some(item);
        }
    }
    None
}

fn main() {
    // ...
    // match pada Option.
    match cari(&daftar, "Roti") {
        Some(item) => println!("ketemu, harga {}", item.harga),
        None => println!("tidak ada"),
    }

    // Method bawaan Option.
    let harga_kopi = cari(&daftar, "Kopi").map(|i| i.harga).unwrap_or(0);
    // ...
}
```

(`'a` di tanda tangan `cari` adalah lifetime; abaikan dulu, dibahas di bab
[A10](A10-lifetime.md).)

`|i| i.harga` di baris terakhir adalah **closure**: fungsi kecil tanpa nama yang
ditulis langsung di tempat pemakaiannya. Parameternya di antara dua garis tegak
`| |`, lalu isinya. Jadi `|i| i.harga` sama dengan fungsi "terima `i`, kembalikan
`i.harga`". `.map(|i| i.harga)` berarti "jika ada item, ambil harganya; jika
`None`, tetap `None`". Closure dibahas lebih lengkap di bab
[A7](A07-koleksi-dan-iterator.md); untuk sekarang cukup bisa membacanya.

Keuntungannya: `Option<&ItemKeranjang>` dan `&ItemKeranjang` adalah tipe berbeda.
Anda tidak bisa memakai hasil `cari` seolah pasti ada; compiler memaksa
menangani `None`. Kesalahan "null pointer" yang umum di bahasa lain tidak bisa
terjadi.

Method yang sering dipakai: `unwrap_or(nilai)`, `map(|x| ...)`, `is_some()`,
`is_none()`, dan `ok_or(error)` untuk mengubahnya menjadi `Result`
(bab [A6](A06-error.md)).

## Di proyek kasir

- `src/models/produk.rs`, struct `Produk`: `kategori_id: Option<i64>` dan
  `barcode: Option<String>`, karena produk boleh tanpa kategori dan tanpa
  barcode. Di database kolomnya boleh `NULL`; di Rust menjadi `None`.
- `src/models/pengguna.rs`, `enum Peran { Pemilik, Kasir }`: dua peran, dan
  `match` di setiap tempat yang membedakan hak akses.
- `src/models/keranjang.rs`, `impl Keranjang`: method `kosong(&self)` dan
  `jumlah_barang(&self)`.
- `src/models/transaksi.rs`: method `batal(&self)` dan `tunai(&self)` membuat
  template cukup menulis `t.batal()` alih-alih membandingkan status.
- `src/services/stok.rs`, enum `HasilPenyesuaian`: varian `TidakBerubah` tanpa
  data, dan `Disesuaikan { selisih, stok_setelah }` dengan data. Hasil stok opname
  tidak mungkin "berubah tanpa selisih".
- `src/error.rs`, enum `AppError`: setiap jenis kegagalan adalah varian, sebagian
  membawa pesan (`Validasi(String)`).

## Latihan

Di `latihan-rust/src/latihan/a05.rs`, lalu `cargo test a05`:

1. `Produk::baru`, `nilai_stok(&self)`, dan `jual(&mut self, jumlah)`.
2. `keterangan(&Pembayaran)`: `match` atas tiga varian enum, termasuk mengambil
   datanya.
3. `cari_harga(daftar, nama)`: kembalikan `Option<i64>`.

## Ringkasan

- Struct mengelompokkan data; `impl` menambahkan fungsi dan method.
- `&self` untuk method yang membaca, `&mut self` untuk yang mengubah.
- Enum menyatakan "salah satu dari"; setiap varian boleh membawa data berbeda.
- `match` atas enum harus menangani semua varian; `if let` untuk satu varian.
- `Option<T>` menggantikan null, dan compiler memaksa menangani `None`.

## Cek pemahaman

1. Kapan method memakai `&self`, `&mut self`, atau tanpa `self` sama sekali? Beri contoh dari `ItemKeranjang`.

<details>
<summary>Jawaban</summary>

`&self` untuk method yang hanya membaca (`subtotal`), `&mut self` untuk yang mengubah (`tambah`), dan tanpa `self` untuk fungsi terkait yang dipanggil lewat nama tipe, biasanya konstruktor (`ItemKeranjang::baru`).

</details>

2. Mengapa `Metode::Tunai { dibayar: i64 }` lebih aman daripada struct dengan field `metode: String` dan `dibayar: i64`?

<details>
<summary>Jawaban</summary>

Dengan enum, hanya varian `Tunai` yang punya `dibayar`. Tidak mungkin menulis pembayaran QRIS yang membawa uang tunai, atau salah ketik nama metode, karena tipenya tidak mengizinkan.

</details>

3. Anda menambah varian `Debit` ke enum `Metode`. Apa yang dilakukan compiler?

<details>
<summary>Jawaban</summary>

Compiler menunjuk setiap `match` atas `Metode` yang belum menangani `Debit`, sehingga tidak ada tempat yang terlewat.

</details>

4. Apa hasil `cari(&daftar, "Kopi").map(|i| i.harga).unwrap_or(0)` jika `Kopi` tidak ada di daftar?

<details>
<summary>Jawaban</summary>

`0`. `cari` mengembalikan `None`, `.map(...)` meneruskan `None` tanpa menjalankan closure-nya, dan `unwrap_or(0)` mengganti `None` dengan `0`.

</details>

5. Kolom `barcode` di database boleh `NULL`. Tipe apa yang dipakai field-nya di struct Rust?

<details>
<summary>Jawaban</summary>

`Option<String>`: `Some(teks)` jika ada barcode, `None` jika kolomnya `NULL`.

</details>
