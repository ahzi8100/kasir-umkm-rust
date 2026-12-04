# A4 — Ownership

**Tujuan:** memahami ownership, konsep yang membuat Rust berbeda dari bahasa lain.
Rust tidak punya *garbage collector*, tetapi juga tidak meminta Anda membebaskan
memori sendiri. Aturan kepemilikan yang dicek compiler menggantikan keduanya.
Bab ini yang paling menantang di Bagian A; luangkan waktu.

Contoh: `latihan-rust/examples/a04_ownership.rs`
(`cargo run --example a04_ownership`).

## Tiga aturan

1. Setiap nilai punya tepat satu **pemilik** (*owner*), yaitu sebuah variabel.
2. Pada satu waktu hanya ada satu pemilik.
3. Saat pemilik keluar dari *scope* (blok `{ }`-nya selesai), nilainya dibuang
   (*drop*) dan memorinya dibebaskan.

Analogi: sebuah nota fisik. Hanya satu orang yang memegangnya. Jika nota
diberikan ke orang lain, Anda tidak memegangnya lagi. Jika pemegang terakhir
pulang, nota dibuang.

## Move

```rust
// latihan-rust/examples/a04_ownership.rs
    // Move: pemilik String berpindah.
    let a = String::from("Teh botol");
    let b = a;
    // println!("{a}"); // error[E0382]: borrow of moved value: `a`
    println!("b = {b}");
```

`let b = a;` tidak menyalin teksnya; kepemilikan **berpindah** (*move*) ke `b`.
Jika `a` masih boleh dipakai, dua variabel akan mengira dirinya pemilik, dan
memori yang sama dibebaskan dua kali. Rust mencegahnya saat kompilasi.

## Clone dan Copy

```rust
// latihan-rust/examples/a04_ownership.rs
    // Clone: salinan baru di memori; keduanya tetap bisa dipakai.
    let c = b.clone();
    println!("b = {b}, c = {c}");

    // Tipe kecil seperti i64 disalin otomatis (Copy), tidak berpindah.
    let x = 5_000;
    let y = x;
    println!("x = {x}, y = {y}");
```

- `.clone()` membuat salinan lengkap. Sengaja ditulis eksplisit, agar terlihat
  bahwa ada biaya menyalin.
- Angka, `bool`, `char`, dan tuple berisi tipe-tipe itu bersifat **Copy**:
  ukurannya kecil dan tetap, jadi disalin otomatis.

## Fungsi juga memindahkan

```rust
// latihan-rust/examples/a04_ownership.rs
fn cetak_nama(nama: String) {
    println!("nama: {nama}");
} // `nama` dibuang (drop) di sini, karena fungsi ini pemiliknya.

    cetak_nama(c);
    // println!("{c}"); // error: `c` sudah dipindahkan ke cetak_nama
```

Memberikan `String` ke fungsi memindahkan kepemilikannya. Sering kali fungsi
hanya perlu *melihat* datanya. Untuk itu ada borrowing.

## Borrowing: `&` dan `&mut`

```rust
// latihan-rust/examples/a04_ownership.rs
// Sengaja `&String` agar jelas bahwa yang dipinjam adalah String milik `b`.
// Clippy akan menyarankan `&str`; alasannya dibahas di bagian String dan &str.
#[allow(clippy::ptr_arg)]
fn panjang(nama: &String) -> usize {
    nama.len()
} // `nama` hanya pinjaman; tidak ada yang dibuang.

fn tambah_tanda(nama: &mut String) {
    nama.push_str(" *");
}

    // Meminjam dengan &: pemilik tetap b.
    println!("panjang b: {}", panjang(&b));

    // Meminjam untuk mengubah dengan &mut.
    let mut nama = String::from("Gula");
    tambah_tanda(&mut nama);
```

**Referensi** (`&`) adalah pinjaman: boleh membaca, tetapi bukan pemilik. Aturan
peminjaman:

- Boleh **banyak** pinjaman baca (`&T`) sekaligus, **atau**
- **satu** pinjaman ubah (`&mut T`), tetapi tidak keduanya pada saat yang sama.

```rust
// latihan-rust/examples/a04_ownership.rs
    let r1 = &nama;
    let r2 = &nama;
    println!("{r1} dan {r2}");
    // let r3 = &mut nama; // error[E0502] jika r1/r2 masih dipakai sesudahnya
```

Mengapa? Jika satu bagian kode mengubah data sementara bagian lain sedang
membacanya, yang membaca bisa melihat data setengah berubah. Aturan ini mencegah
*data race* bahkan sebelum program dijalankan, dan menjadi dasar keamanan
konkurensi di bab [A11](A11-async-dan-konkurensi.md).

Pinjaman juga tidak boleh hidup lebih lama dari pemiliknya. Topik ini dibahas di
bab [A10](A10-lifetime.md).

## `String` dan `&str`, serta slice

```rust
// latihan-rust/examples/a04_ownership.rs
fn kata_pertama(teks: &str) -> &str {
    match teks.find(' ') {
        Some(posisi) => &teks[..posisi],
        None => teks,
    }
}

    let teks: String = String::from("Mi instan goreng");
    let kata: &str = kata_pertama(&teks);

    // Literal teks adalah &str yang hidup selama program berjalan.
    let literal: &str = "Kopi susu";
    println!("{}", kata_pertama(literal));
```

| | `String` | `&str` |
| --- | --- | --- |
| Kepemilikan | memiliki teksnya | meminjam teks milik orang lain |
| Bisa bertambah | ya (`push_str`) | tidak |
| Contoh | isian form, data dari database | literal `"Teh"`, potongan teks |

- `&teks[..posisi]` adalah **slice**: pinjaman atas sebagian teks, tanpa
  menyalin. Hal yang sama berlaku untuk array dan `Vec`: `&nominal[..2]` bertipe
  `&[i32]`.
- Aturan praktis: parameter fungsi memakai `&str`, karena bisa menerima `&String`
  maupun literal. Field struct yang menyimpan teks memakai `String`.

## Di proyek kasir

- Hampir semua fungsi service menerima `db: &PgPool`, yaitu pinjaman pool
  database, bukan pemiliknya. Contohnya
  `pub async fn ringkasan(db: &PgPool, periode: &Periode, zona: Tz)` di
  `src/services/laporan.rs`.
- `src/services/stok.rs`, fungsi `ubah_stok(tx: &mut Transaction<'_, Postgres>, ...)`:
  transaksi database dipinjam untuk diubah (`&mut`), karena query di dalamnya
  ikut transaksi itu.
- `src/util/validasi.rs`, fungsi `teks_wajib(nilai: &str, maks: usize)`: menerima
  pinjaman teks, lalu mengembalikan `String` baru yang sudah di-trim (dibungkus
  `Result`, bab [A6](A06-error.md)).
- Struct model seperti `Produk` di `src/models/produk.rs` menyimpan `nama: String`:
  struct itu pemilik datanya.
- `.clone()` dipakai dengan sengaja, misalnya `state.clone()` di
  `src/routes/mod.rs`. `AppState` murah di-clone karena isinya `Arc`
  (bab [A11](A11-async-dan-konkurensi.md)).

## Latihan

Di `latihan-rust/src/latihan/a04.rs`, lalu `cargo test a04`:

1. `tambah_satuan(&mut nama, satuan)`: ubah `String` yang dipinjam.
2. `kata_pertama(teks)`: kembalikan slice dari teks itu sendiri. Tesnya
   memeriksa bahwa hasilnya menunjuk ke memori yang sama, bukan salinan.
3. `gabung_nama(depan, belakang)`: fungsi yang memiliki `depan`, mengubahnya,
   lalu mengembalikannya.

## Ringkasan

- Setiap nilai punya satu pemilik; nilai dibuang saat pemiliknya keluar scope.
- Assignment dan pemanggilan fungsi memindahkan (*move*) tipe seperti `String`;
  tipe kecil (`i64`, `bool`) disalin (*Copy*).
- `.clone()` membuat salinan dengan biaya yang terlihat.
- `&T` untuk meminjam baca (boleh banyak), `&mut T` untuk meminjam ubah (hanya
  satu).
- Parameter teks pakai `&str`; field teks pakai `String`.
