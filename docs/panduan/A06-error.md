# A6 — Error

**Tujuan:** menangani kegagalan dengan cara Rust. Rust tidak punya *exception*.
Fungsi yang bisa gagal mengembalikan `Result`, dan operator `?` membuat penerusan
error tetap ringkas. Bab ini juga menjelaskan mengapa aplikasi kasir melarang
`unwrap()` dan bagaimana membuat tipe error sendiri dengan `thiserror`.

Contoh: `latihan-rust/examples/a06_error.rs` (`cargo run --example a06_error`).

## `Result`

```rust
enum Result<T, E> {
    Ok(T),   // berhasil, membawa nilai
    Err(E),  // gagal, membawa error
}
```

Seperti `Option` (bab [A5](A05-struct-dan-enum.md)), tetapi sisi gagalnya membawa
keterangan *mengapa* gagal.

```rust
// latihan-rust/examples/a06_error.rs
/// Result<T, E>: berhasil dengan nilai T (Ok), atau gagal dengan error E (Err).
fn baca_jumlah(teks: &str) -> Result<i32, ErrorKasir> {
    teks.trim()
        .parse::<i32>()
        .map_err(|_| ErrorKasir::BukanAngka(teks.to_string()))
}
```

`parse` mengembalikan `Result` dengan error bawaan pustaka standar. `map_err`
mengganti error itu dengan error milik kita. Argumennya sebuah closure (bab
[A5](A05-struct-dan-enum.md)): `|_| ...` menerima error lama, mengabaikannya
(`_`), lalu menghasilkan error baru.

`parse::<i32>()` memakai *turbofish* `::<i32>` untuk menyebut tipe hasil yang
diinginkan, karena `parse` bisa menghasilkan banyak tipe angka.

Karena tanda tangan fungsi menyebut `Result`, pemanggil langsung tahu fungsi ini
bisa gagal, dan compiler memperingatkan jika hasilnya diabaikan.

## Error kustom dengan `thiserror`

```rust
// latihan-rust/examples/a06_error.rs
use thiserror::Error;

/// Error kustom. `#[error(...)]` menentukan pesan saat ditampilkan.
#[derive(Debug, Error)]
enum ErrorKasir {
    #[error("jumlah \"{0}\" bukan angka")]
    BukanAngka(String),
    #[error("stok {nama} tinggal {sisa}")]
    StokKurang { nama: String, sisa: i32 },
}
```

Tipe error biasanya enum, satu varian untuk setiap jenis kegagalan. Crate
`thiserror` menulis implementasi trait `Display` dan `Error` dari atribut
`#[error(...)]`, sehingga `error.to_string()` menghasilkan pesan yang rapi.

## Operator `?`

```rust
// latihan-rust/examples/a06_error.rs
/// Operator `?`: jika hasilnya Err, langsung kembalikan error itu dari fungsi
/// ini; jika Ok, ambil nilainya dan lanjut.
fn tambah_ke_keranjang(nama: &str, stok: i32, isian: &str) -> Result<i32, ErrorKasir> {
    let jumlah = baca_jumlah(isian)?;
    cek_stok(nama, stok, jumlah)?;
    Ok(jumlah)
}
```

Tanpa `?`, setiap baris harus ditulis dengan `match` panjang. Dengan `?`, alur
"berhasil" terbaca lurus dari atas ke bawah, dan setiap kegagalan otomatis
diteruskan ke pemanggil.

`?` juga bisa mengubah tipe error secara otomatis, jika ada `impl From<ErrorLain>
for ErrorKita`. Di `thiserror`, atribut `#[from]` menuliskannya untuk Anda.

```rust
// latihan-rust/examples/a06_error.rs
fn main() {
    for isian in ["2", "dua", "10"] {
        match tambah_ke_keranjang("Teh botol", 5, isian) {
            Ok(jumlah) => println!("{isian:>4}: masuk keranjang {jumlah}"),
            Err(error) => println!("{isian:>4}: gagal, {error}"),
        }
    }
    // ...
}
```

## Mengapa menghindari `unwrap()`

```rust
// latihan-rust/examples/a06_error.rs
fn main() {
    // ...
    // unwrap() mengambil nilai Ok, tetapi panic (program berhenti) jika Err.
    // Aman di sini karena "7" pasti angka; di kode aplikasi, hindari.
    let tujuh: i32 = "7".parse().unwrap();

    // Cara aman tanpa panic: unwrap_or memberi nilai cadangan.
    let nol: i32 = "abc".parse().unwrap_or(0);
    // ...
}
```

`unwrap()` (dan `expect("pesan")`) berkata: "saya yakin ini tidak gagal; jika
gagal, hentikan program". Di server web, satu `unwrap()` yang salah tebak berarti
request itu berakhir dengan koneksi terputus, tanpa pesan yang jelas bagi
pengguna. Lebih baik kembalikan error lewat `?` agar bisa ditampilkan dengan
rapi.

`unwrap()` masih wajar di:

- **tes**: jika gagal, memang tesnya harus gagal;
- **startup** yang tidak bisa dilanjutkan, misalnya konfigurasi wajib tidak ada.
  Meski begitu, pesan yang jelas tetap lebih baik.

## `panic!`

```rust
// latihan-rust/examples/a06_error.rs
fn main() {
    // ...
    // panic! untuk keadaan yang seharusnya mustahil (bug), bukan untuk input salah.
    let diskon = 10;
    if diskon > 100 {
        panic!("diskon lebih dari 100% tidak mungkin: {diskon}");
    }
    // ...
}
```

Pembagian tugasnya:

- **`Result`** untuk kegagalan yang wajar terjadi: input salah, stok kurang,
  database mati.
- **`panic!`** untuk bug, keadaan yang seharusnya tidak pernah terjadi jika
  kodenya benar.

## Di proyek kasir

- `src/error.rs`, enum `AppError`: satu tipe error untuk seluruh aplikasi, dengan
  `thiserror`. Varian `Database(#[from] sqlx::Error)` membuat `?` pada query
  sqlx otomatis menjadi `AppError::Database`.
- Setiap handler mengembalikan `Result<impl IntoResponse, AppError>` dan memakai
  `?`. Bagaimana `AppError` menjadi halaman error dijelaskan di
  [B1](B01-fondasi.md) dan [B7](B07-keamanan.md).
- `src/util/rupiah.rs`: `parse_rupiah` mengembalikan `Result<i64, ErrorRupiah>`,
  dengan varian `Kosong`, `Koma`, `Negatif`, dan lainnya.
- `src/main.rs` dan `src/config.rs`: startup memakai crate `anyhow`, yang cocok
  untuk program (bukan pustaka). `.with_context(|| ...)` menambah keterangan, dan
  `bail!("...")` mengembalikan error dengan pesan.
- `CLAUDE.md`: "Tanpa `unwrap()`/`expect()` di kode aplikasi (kecuali startup dan
  tes)."
- `src/services/batas_login.rs`: `lock().unwrap_or_else(PoisonError::into_inner)`
  sebagai pengganti `unwrap()` pada `Mutex` (bab
  [A11](A11-async-dan-konkurensi.md)).

## Latihan

Di `latihan-rust/src/latihan/a06.rs`, lalu `cargo test a06`. Tipe `ErrorBayar`
sudah disediakan.

1. `parse_nominal(teks)`: `parse` + `map_err`, lalu tolak angka negatif.
2. `kembalian(total, dibayar)`: `Err(ErrorBayar::UangKurang { kurang })` jika
   kurang.
3. `bayar(total, teks)`: gabungkan keduanya dengan `?` dalam dua baris.

## Ringkasan

- Fungsi yang bisa gagal mengembalikan `Result<T, E>`.
- `?` meneruskan error ke pemanggil dan membuat alur berhasil mudah dibaca.
- Buat tipe error sendiri berupa enum; `thiserror` menulis pesan dan konversinya.
- Hindari `unwrap()` di kode aplikasi; wajar di tes dan startup.
- `panic!` untuk bug, `Result` untuk kegagalan yang wajar.

## Cek pemahaman

1. Apa bedanya `Option<T>` dan `Result<T, E>`? Kapan memakai masing-masing?

<details>
<summary>Jawaban</summary>

Keduanya menyatakan "mungkin tidak ada hasil". `Option` hanya berkata ada (`Some`) atau tidak ada (`None`), cocok untuk pencarian. `Result` membawa keterangan mengapa gagal (`Err(e)`), cocok untuk operasi yang bisa gagal karena berbagai sebab, seperti membaca input atau query database.

</details>

2. Apa yang dilakukan `?` di baris `let jumlah = baca_jumlah(isian)?;`?

<details>
<summary>Jawaban</summary>

Jika `baca_jumlah` mengembalikan `Ok(n)`, `jumlah` berisi `n` dan fungsi lanjut. Jika `Err(e)`, fungsi saat ini langsung berhenti dan mengembalikan `Err(e)` ke pemanggilnya. `?` hanya bisa dipakai di fungsi yang juga mengembalikan `Result` (atau `Option`).

</details>

3. Mengapa handler web sebaiknya tidak memakai `.unwrap()` pada hasil query database?

<details>
<summary>Jawaban</summary>

Jika query gagal, misalnya database sedang mati, `unwrap()` membuat panic. Request itu berakhir tanpa pesan yang jelas. Dengan `?`, error diteruskan sebagai `AppError` dan ditampilkan sebagai halaman error yang rapi.

</details>

4. Pengguna mengetik "dua" di kolom jumlah. Pakai `panic!` atau `Result`?

<details>
<summary>Jawaban</summary>

`Result`. Input salah adalah kegagalan yang wajar terjadi, bukan bug. `panic!` hanya untuk keadaan yang seharusnya mustahil jika kodenya benar.

</details>

5. Apa guna atribut `#[from]` pada varian `Database(#[from] sqlx::Error)`?

<details>
<summary>Jawaban</summary>

`thiserror` menulis `impl From<sqlx::Error> for AppError`. Dengan itu, `?` pada query sqlx otomatis mengubah `sqlx::Error` menjadi `AppError::Database`, tanpa `map_err`.

</details>
