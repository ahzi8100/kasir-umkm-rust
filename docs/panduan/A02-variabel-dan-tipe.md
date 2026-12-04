# A2 — Variabel dan tipe

**Tujuan:** memahami cara Rust menyimpan nilai: variabel yang bawaannya tidak
bisa diubah, tipe-tipe dasar, dan apa yang terjadi jika angka melewati batasnya.
Bab ini juga menjelaskan mengapa aplikasi kasir menyimpan uang sebagai bilangan
bulat, bukan pecahan.

Semua contoh di bab ini ada di `latihan-rust/examples/a02_tipe.rs`
(`cargo run --example a02_tipe`).

## `let` dan `mut`

```rust
// latihan-rust/examples/a02_tipe.rs
fn main() {
    // let membuat variabel. Bawaannya tidak bisa diubah (immutable).
    let harga = 3_500; // garis bawah hanya pemisah agar mudah dibaca
    // harga = 4_000;  // error[E0384]: cannot assign twice to immutable variable

    // mut membuat variabel bisa diubah.
    let mut jumlah = 1;
    jumlah += 1;
    println!("{jumlah} × {harga} = {}", jumlah * harga);
    // ...
}
```

Mengapa bawaannya tidak bisa diubah? Karena kebanyakan nilai memang tidak perlu
berubah. Saat membaca kode, `let` tanpa `mut` adalah janji bahwa nilainya tetap
sama sampai akhir, jadi Anda tidak perlu menelusuri baris lain untuk mencari
perubahannya.

Rust biasanya bisa menebak tipe sendiri (*type inference*). `3_500` dianggap
`i32` jika tidak ada petunjuk lain.

## Shadowing

```rust
// latihan-rust/examples/a02_tipe.rs
fn main() {
    // ...
    let isian = " 2500 ";
    let isian: i64 = isian.trim().parse().unwrap_or(0);
    // ...
}
```

`let` kedua membuat variabel **baru** dengan nama yang sama, bahkan dengan tipe
berbeda. Ini berguna saat mengubah bentuk data, misalnya teks isian form menjadi
angka. Nama lama tidak bisa dipakai lagi. Bedanya dengan `mut`: `mut` mengubah isi
variabel yang sama dan tipenya harus tetap.

## Tipe dasar

```rust
// latihan-rust/examples/a02_tipe.rs
fn main() {
    // ...
    let selisih: i32 = -3; // selisih stok opname bisa negatif
    let rupiah: i64 = 1_500_000;
    let persen: f64 = 2.5; // jangan pakai f64 untuk uang (lihat bab ini)

    let aktif: bool = true;
    let huruf: char = 'R';
    // ...
}
```

| Tipe | Isi | Batas |
| --- | --- | --- |
| `i32` | bilangan bulat bertanda | ±2,1 miliar |
| `i64` | bilangan bulat bertanda | ±9,2 × 10¹⁸ |
| `u8`, `u32`, `u64` | bilangan bulat tanpa tanda (≥ 0) | `u8`: 0–255 |
| `usize` | bilangan bulat untuk indeks dan panjang | tergantung komputer |
| `f64` | bilangan pecahan | sekitar 15 digit akurat |
| `bool` | `true` atau `false` | |
| `char` | satu karakter Unicode, ditulis `'R'` | |

Teks (`String` dan `&str`) dibahas di bab [A4](A04-ownership.md).

## Tuple, array, dan konstanta

```rust
// latihan-rust/examples/a02_tipe.rs
/// Konstanta: nilainya tetap, tipenya wajib ditulis, namanya HURUF_BESAR.
const MAKS_ITEM_KERANJANG: u32 = 100;

fn main() {
    // ...
    // Tuple: beberapa nilai berbeda tipe dalam satu ikatan.
    let produk: (&str, i64) = ("Teh botol", 5_000);
    let (nama, harga_teh) = produk; // destructuring
    println!("{nama}: {harga_teh} (atau {})", produk.1);

    // Array: panjang tetap, tipe sama.
    let nominal_cepat = [20_000, 50_000, 100_000];
    println!("nominal pertama {}, ada {}", nominal_cepat[0], nominal_cepat.len());
    // ...
}
```

- **Tuple** cocok untuk mengembalikan beberapa nilai dari fungsi. Elemennya
  diambil dengan `.0`, `.1`, atau dibongkar dengan `let (a, b) = ...`
  (*destructuring*).
- **Array** panjangnya tetap dan diketahui saat kompilasi. Daftar yang bisa
  bertambah memakai `Vec` (bab [A7](A07-koleksi-dan-iterator.md)).
- **`const`** untuk nilai tetap yang dipakai di banyak tempat. Nilainya harus
  bisa dihitung saat kompilasi.

## Overflow dan `checked_add`

Setiap tipe angka punya batas. Apa yang terjadi jika batas itu dilewati?

```rust
// latihan-rust/examples/a02_tipe.rs
fn main() {
    // ...
    // Overflow: i32 paling besar 2.147.483.647.
    let besar: i32 = i32::MAX;
    // besar + 1 membuat program panic di mode debug.
    // checked_add mengembalikan None alih-alih panic.
    println!("{:?}", besar.checked_add(1)); // None
    println!("{:?}", 2_i32.checked_add(3)); // Some(5)
    // ...
}
```

- Di mode **debug**, overflow membuat program berhenti (*panic*) dengan pesan
  `attempt to add with overflow`.
- Di mode **release**, pemeriksaan itu dimatikan demi kecepatan, dan angkanya
  "berputar" ke nilai negatif tanpa peringatan. Untuk uang, ini bencana.
- `checked_add`, `checked_sub`, dan `checked_mul` mengembalikan `Some(hasil)` jika
  aman, atau `None` jika overflow. `Option` dibahas lengkap di bab
  [A5](A05-struct-dan-enum.md); untuk sekarang cukup tahu bahwa hasilnya bisa
  "ada" atau "tidak ada".

## Mengapa uang tidak memakai `f64`

```rust
// latihan-rust/examples/a02_tipe.rs
fn main() {
    // ...
    println!("0.1 + 0.2 = {}", 0.1 + 0.2); // 0.30000000000000004
}
```

`f64` menyimpan angka dalam basis dua. Banyak pecahan desimal, seperti 0,1,
tidak bisa disimpan persis. Selisih kecil seperti ini menumpuk di laporan dan
membuat total tidak cocok. Rupiah tidak punya sen, jadi bilangan bulat `i64`
sudah pas.

## Di proyek kasir

- Uang selalu `i64` Rupiah utuh, disimpan sebagai `BIGINT` di database. Aturan
  ini ada di `CLAUDE.md`, dan tidak ada `f32`/`f64` di seluruh kode aplikasi.
- `src/models/mod.rs`: `pub const MAKS_NOMINAL: i64 = 1_000_000_000_000;`, batas
  nominal yang diterima form.
- `src/services/transaksi.rs`, fungsi `hitung_pembayaran`: subtotal, diskon, dan
  kembalian dihitung dengan `checked_sub`, `checked_mul`, dan `checked_add`.
  Overflow menjadi error yang ditangani, bukan angka yang salah.
- `src/models/produk.rs` (`pub stok: i32`) dan `migrations/0003_produk_stok.sql`
  (`stok INTEGER ... CHECK (stok >= 0)`): stok cukup memakai `i32`, dan database
  menolak stok negatif.

## Latihan

Di `latihan-rust/src/latihan/a02.rs`, lalu `cargo test a02`:

1. `total(harga, jumlah)`: total harga.
2. `tambah_aman(a, b)`: jumlahkan tanpa overflow dengan `checked_add`.
3. `pecah_ribuan(nominal)`: kembalikan tuple `(ribuan, sisa)` dengan `/` dan `%`.

## Ringkasan

- `let` bawaannya immutable; tambahkan `mut` jika memang perlu diubah.
- Shadowing membuat variabel baru dengan nama sama, boleh beda tipe.
- Pilih tipe angka sesuai kebutuhan: `i64` untuk uang, `i32` untuk stok, `usize`
  untuk indeks.
- Overflow membuat panic di debug dan diam-diam salah di release; pakai
  `checked_*` untuk perhitungan penting.
- Jangan pernah memakai `f64` untuk uang.

## Cek pemahaman

1. Mengapa kode `let stok = 10; stok = 9;` ditolak, dan apa perbaikannya?

<details>
<summary>Jawaban</summary>

Variabel dari `let` bawaannya tidak bisa diubah (*immutable*). Tulis `let mut stok = 10;` jika nilainya memang perlu berubah.

</details>

2. Apa bedanya shadowing (`let isian = isian.trim();`) dengan mengubah variabel `mut`?

<details>
<summary>Jawaban</summary>

Shadowing membuat variabel **baru** dengan nama yang sama, dan boleh berbeda tipe, misalnya dari teks menjadi angka. `mut` mengubah isi variabel yang sama, dan tipenya harus tetap.

</details>

3. Mengapa uang di proyek kasir memakai `i64`, bukan `f64`?

<details>
<summary>Jawaban</summary>

`f64` menyimpan pecahan biner yang tidak tepat: `0.1 + 0.2` menghasilkan `0.30000000000000004`. Selisih kecil seperti itu menumpuk di laporan. Rupiah tidak punya sen, jadi `i64` (bilangan bulat) tepat dan cukup besar.

</details>

4. Apa hasil `i32::MAX.checked_add(1)` dan `5_i32.checked_add(3)`? Mengapa tidak memakai `+` biasa untuk total uang?

<details>
<summary>Jawaban</summary>

`None` dan `Some(8)`. Dengan `+` biasa, overflow membuat panic di mode debug dan diam-diam menghasilkan angka salah di mode release. `checked_add` memaksa kita menangani kemungkinan overflow.

</details>

5. Tipe angka apa yang cocok untuk indeks `Vec`, jumlah stok, dan harga di proyek kasir?

<details>
<summary>Jawaban</summary>

`usize` untuk indeks, `i32` untuk stok (boleh negatif saat penyesuaian), dan `i64` untuk uang.

</details>
