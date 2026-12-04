# A3 — Fungsi dan alur

**Tujuan:** menulis fungsi, memahami beda ekspresi dan statement, lalu
mengendalikan alur program dengan `if`, perulangan, dan `match`. Di Rust,
hampir semuanya adalah ekspresi yang menghasilkan nilai, dan itu membuat kode
lebih ringkas.

Contoh: `latihan-rust/examples/a03_alur.rs` (`cargo run --example a03_alur`).

## Fungsi

```rust
// latihan-rust/examples/a03_alur.rs
/// Fungsi dengan parameter dan nilai kembali. Baris terakhir tanpa titik koma
/// adalah nilai yang dikembalikan.
fn subtotal(harga: i64, jumlah: i64) -> i64 {
    harga * jumlah
}

/// Fungsi tanpa nilai kembali (sebenarnya mengembalikan `()`).
fn cetak_garis() {
    println!("------------------");
}
```

- Tipe setiap parameter wajib ditulis. Rust tidak menebak tipe di tanda tangan
  fungsi, supaya fungsi bisa dipahami tanpa membaca isinya.
- `-> i64` adalah tipe nilai kembali.
- Komentar `///` adalah dokumentasi; rust-analyzer menampilkannya saat kursor di
  atas nama fungsi.

## Ekspresi dan statement

Perhatikan `harga * jumlah` tanpa titik koma. Itu **ekspresi**: sesuatu yang
menghasilkan nilai. Jika diberi titik koma (`harga * jumlah;`), ia menjadi
**statement**: perintah yang nilainya dibuang, dan fungsi akan mengembalikan `()`
(unit, "tidak ada apa-apa"). Compiler lalu protes: `expected i64, found ()`.

`return nilai;` juga bisa dipakai, terutama untuk keluar lebih awal. Gaya Rust
yang umum: `return` hanya untuk keluar awal, dan baris terakhir tanpa titik koma
untuk hasil normal.

Blok `{ }` juga ekspresi:

```rust
// latihan-rust/examples/a03_alur.rs
fn main() {
    // ...
    let total = {
        let a = subtotal(3_500, 2);
        let b = subtotal(4_000, 1);
        a + b
    };
    // ...
}
```

## `if` sebagai ekspresi

```rust
// latihan-rust/examples/a03_alur.rs
fn main() {
    // ...
    let stok = 3;
    let status = if stok == 0 {
        "habis"
    } else if stok <= 5 {
        "menipis"
    } else {
        "aman"
    };
    // ...
}
```

- Kondisi tidak perlu tanda kurung, dan harus bertipe `bool`. Rust tidak
  menganggap angka 0 sebagai "salah" seperti beberapa bahasa lain.
- Karena `if` menghasilkan nilai, semua cabangnya harus bertipe sama.

## Perulangan: `loop`, `while`, `for`

```rust
// latihan-rust/examples/a03_alur.rs
fn main() {
    // ...
    // loop berulang sampai break; break bisa membawa nilai.
    let mut uang = 0;
    let lembar = loop {
        uang += 20_000;
        if uang >= 50_000 {
            break uang / 20_000;
        }
    };

    // while berulang selama kondisinya benar.
    let mut sisa = 3;
    while sisa > 0 {
        println!("sisa {sisa}");
        sisa -= 1;
    }

    // for berjalan di atas range atau koleksi.
    for nomor in 1..=3 {
        println!("antrean {nomor}");
    }
    for nominal in [20_000, 50_000, 100_000] {
        println!("tombol Rp{nominal}");
    }
    // ...
}
```

- `loop` untuk perulangan tanpa batas yang dihentikan dari dalam.
- `while` jika ada kondisi berhenti yang jelas.
- `for` paling sering dipakai. `1..=3` berarti 1, 2, 3; `1..3` berarti 1, 2
  (ujung kanan tidak ikut).

## `match`

```rust
// latihan-rust/examples/a03_alur.rs
fn main() {
    // ...
    let kode = 2;
    let metode = match kode {
        1 => "Tunai",
        2 => "QRIS",
        3 | 4 => "Transfer atau debit",
        _ => "Tidak dikenal",
    };

    let jam = 14;
    let salam = match jam {
        0..=10 => "Selamat pagi",
        11..=14 => "Selamat siang",
        15..=18 => "Selamat sore",
        _ => "Selamat malam",
    };
    // ...
}
```

`match` mirip deretan `if`, dengan dua kelebihan:

- **Harus lengkap** (*exhaustive*). Jika ada kemungkinan yang terlewat, kode tidak
  bisa dikompilasi. `_` menangkap semua sisanya.
- Polanya kaya: beberapa nilai sekaligus (`3 | 4`), rentang (`0..=10`), dan nanti
  bongkar struct dan enum (bab [A5](A05-struct-dan-enum.md)).

## Di proyek kasir

- `src/routes/dasbor.rs`, fungsi `nama_hari`: `match tanggal.weekday()` mengubah
  hari menjadi "Sen", "Sel", dan seterusnya.
- `src/models/transaksi.rs`, `impl FromStr for MetodeBayar`: `match` atas teks
  `"tunai"`, `"qris"`, dan lainnya; teks lain menjadi error.
- `src/util/rupiah.rs`, fungsi `parse_rupiah`: beberapa `if` dengan `return Err(...)`
  untuk keluar lebih awal saat isian kosong, memakai koma, atau negatif.
- `src/util/rupiah.rs`, fungsi `format_rupiah`: perulangan `for` atas setiap
  digit untuk menyisipkan titik ribuan.

## Latihan

Di `latihan-rust/src/latihan/a03.rs`, lalu `cargo test a03`:

1. `status_stok(stok, minimum)`: `"habis"`, `"menipis"`, atau `"aman"` dengan
   `if`/`else if`.
2. `jumlah_sampai(n)`: 1 + 2 + … + n dengan `for` dan `1..=n`.
3. `nama_metode(kode)`: nama metode bayar dengan `match`.

## Ringkasan

- Tipe parameter dan nilai kembali fungsi wajib ditulis.
- Ekspresi menghasilkan nilai; titik koma mengubahnya menjadi statement.
- `if`, blok, `loop`, dan `match` semuanya ekspresi.
- `for` dengan range (`1..=n`) adalah perulangan yang paling umum.
- `match` harus menangani semua kemungkinan; `_` menangkap sisanya.

## Cek pemahaman

1. Fungsi berikut ditolak dengan pesan `expected i64, found ()`. Mengapa?

   ```rust
   fn subtotal(harga: i64, jumlah: i64) -> i64 {
       harga * jumlah;
   }
   ```

<details>
<summary>Jawaban</summary>

Titik koma mengubah `harga * jumlah` dari ekspresi menjadi statement, sehingga nilainya dibuang dan fungsi mengembalikan `()`. Hapus titik koma di baris terakhir.

</details>

2. Apa nilai `status` jika `stok` bernilai 0?

   ```rust
   let status = if stok == 0 { "habis" } else { "ada" };
   ```

<details>
<summary>Jawaban</summary>

`"habis"`. `if` adalah ekspresi, jadi hasil cabang yang terpilih langsung menjadi nilai `status`. Kedua cabang harus bertipe sama.

</details>

3. Berapa kali isi perulangan `for nomor in 1..3` dijalankan? Bagaimana dengan `1..=3`?

<details>
<summary>Jawaban</summary>

`1..3` berisi 1 dan 2 (dua kali; batas atas tidak ikut). `1..=3` berisi 1, 2, dan 3 (tiga kali).

</details>

4. Mengapa `match kode { 1 => "Tunai", 2 => "QRIS" }` dengan `kode: i32` ditolak, dan apa perbaikannya?

<details>
<summary>Jawaban</summary>

`match` harus menangani semua kemungkinan, sedangkan `i32` punya miliaran nilai lain. Tambahkan cabang `_ => "Tidak dikenal"` untuk menangkap sisanya.

</details>
