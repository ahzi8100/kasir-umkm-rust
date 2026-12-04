# A10 — Lifetime

**Tujuan:** memahami mengapa lifetime ada dan cara membaca anotasi seperti
`<'a>` dan `'static`. Kabar baiknya: di kebanyakan kode Anda tidak perlu
menulisnya sama sekali. Bab ini membekali Anda untuk membaca tanda tangan fungsi
yang memakainya, dan untuk memahami pesan error compiler tentangnya.

Contoh: `latihan-rust/examples/a10_lifetime.rs`
(`cargo run --example a10_lifetime`).

## Masalah yang dicegah: pinjaman yang menggantung

Pinjaman (bab [A4](A04-ownership.md)) tidak boleh hidup lebih lama dari pemilik
datanya. Jika boleh, pinjaman itu akan menunjuk ke memori yang sudah dibebaskan
(*dangling reference*), sumber bug dan celah keamanan yang terkenal di C dan C++.

**Lifetime** adalah cara compiler melacak berapa lama setiap pinjaman sah.
Biasanya compiler menghitungnya sendiri. Anotasi baru diperlukan jika compiler
tidak bisa menebak hubungan antarpinjaman.

## Anotasi pada fungsi

```rust
// latihan-rust/examples/a10_lifetime.rs
/// Tanpa `'a`, compiler tidak tahu hasilnya meminjam dari `a` atau dari `b`.
/// Dengan `'a`: hasilnya hidup paling lama selama yang terpendek di antara keduanya.
fn lebih_panjang<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() > a.len() { b } else { a }
}
```

- `<'a>` mendeklarasikan sebuah lifetime bernama `a` (dibaca "lifetime a").
- `&'a str` berarti "pinjaman teks yang sah selama `'a`".
- Tanda tangan ini menjanjikan: hasilnya meminjam dari salah satu input, jadi
  hanya boleh dipakai selama **kedua** input masih hidup.

Anotasi tidak mengubah berapa lama data hidup. Ia hanya *menjelaskan hubungan*,
supaya compiler bisa memeriksa pemanggilnya:

```rust
// latihan-rust/examples/a10_lifetime.rs
fn main() {
    let a = String::from("Teh botol");
    let hasil;
    {
        let b = String::from("Kopi");
        hasil = lebih_panjang(&a, &b);
        println!("lebih panjang: {hasil}");
    }
    // println!("{hasil}"); // error[E0597]: `b` does not live long enough
    // (hasil bisa saja meminjam dari b, yang sudah dibuang di akhir blok)
    // ...
}
```

## Lifetime elision: kapan tidak perlu ditulis

```rust
// latihan-rust/examples/a10_lifetime.rs
/// Satu input referensi: lifetime tidak perlu ditulis (lifetime elision).
/// Compiler menganggap hasilnya meminjam dari `teks`.
fn tanpa_spasi(teks: &str) -> &str {
    teks.trim()
}
```

Aturan *elision* membuat compiler mengisi lifetime sendiri dalam kasus umum:

- Jika hanya ada **satu** input referensi, hasilnya dianggap meminjam dari situ.
- Pada method dengan `&self`, hasilnya dianggap meminjam dari `self`.

Karena itu `kata_pertama(teks: &str) -> &str` di bab A4 tidak perlu anotasi,
sedangkan `lebih_panjang` dengan dua input perlu.

## Struct yang menyimpan pinjaman

```rust
// latihan-rust/examples/a10_lifetime.rs
/// Struct yang menyimpan referensi wajib menyebut lifetime-nya.
struct BarisStruk<'a> {
    nama: &'a str,
    harga: i64,
}

impl<'a> BarisStruk<'a> {
    fn nama(&self) -> &'a str {
        self.nama
    }
}
```

`BarisStruk<'a>` berarti: struct ini tidak boleh hidup lebih lama dari teks yang
dipinjam field `nama`. Struct yang menyimpan data milik sendiri (`String`) tidak
butuh lifetime. Karena itu struct model di proyek kasir hampir selalu memakai
`String`: lebih sederhana.

`'_` (*anonymous lifetime*) dipakai jika lifetime harus disebut tetapi namanya
tidak penting: "ada lifetime di sini, tebak sendiri".

## `'static`

```rust
// latihan-rust/examples/a10_lifetime.rs
/// 'static: hidup selama program berjalan. Literal teks selalu 'static.
fn salam_toko() -> &'static str {
    "Terima kasih, selamat belanja kembali"
}
```

Literal teks tertanam di dalam file program, jadi ada sejak program mulai
sampai selesai. `&'static str` cocok untuk teks tetap seperti label dan pesan.

`'static` juga muncul sebagai **syarat tipe**, misalnya `F: 'static` di tanda
tangan `tokio::spawn` (bab [A11](A11-async-dan-konkurensi.md)). Artinya sedikit
berbeda: tipe itu tidak boleh memuat pinjaman yang bisa habis lebih dulu. Data
yang dimiliki sendiri, seperti `String`, `Vec`, atau `Arc<...>`, memenuhi syarat
ini walaupun tidak hidup selamanya, karena tidak meminjam dari siapa pun.

Jangan menambahkan `'static` hanya untuk membungkam error compiler. Jika compiler
mengeluh soal lifetime, biasanya solusinya mengubah kepemilikan, misalnya
mengembalikan `String` alih-alih `&str`.

## Di proyek kasir

- **SQL hanya dari teks tetap.** Di sqlx 0.9, `sqlx::query_as` menerima teks SQL
  lewat trait `SqlSafeStr`, yang diimplementasikan untuk `&'static str`. `String`
  hasil `format!` ditolak compiler, kecuali dibungkus `AssertSqlSafe` dengan
  sengaja. Lifetime `'static` di sini menjadi pagar keamanan: SQL tidak bisa
  dirangkai dari input pengguna secara tidak sengaja. Lihat [B3](B03-produk.md).
- `src/models/transaksi.rs`: `pub fn as_str(&self) -> &'static str` pada
  `MetodeBayar` mengembalikan teks tetap seperti `"qris"`.
- `src/routes/dasbor.rs`: `fn nama_hari(tanggal: NaiveDate) -> &'static str`.
- `src/routes/mod.rs`: `pub const CSP: &str = "..."`; konstanta teks otomatis
  `'static`.
- `src/services/stok.rs`: `ubah_stok(tx: &mut Transaction<'_, Postgres>, ...)`.
  Transaksi sqlx meminjam koneksi dari pool; `'_` menyatakan ada lifetime tanpa
  perlu memberinya nama.
- `src/services/batas_login.rs`: `fn catatan(&self) -> MutexGuard<'_, CatatanGagal>`.
  Guard kunci tidak boleh hidup lebih lama dari `BatasLogin` yang dikuncinya.

## Latihan

Di `latihan-rust/src/latihan/a10.rs`, lalu `cargo test a10`. Tanda tangannya
sudah lengkap; pelajari bentuknya, lalu isi badannya.

1. `lebih_panjang<'a>(a, b)`: kembalikan salah satu pinjaman.
2. `Catatan<'a>::kata(&self) -> Vec<&'a str>`: kata-kata yang meminjam teks asli.
3. `nama_satuan(kode) -> &'static str`: hasilnya tidak meminjam dari `kode`.

## Ringkasan

- Lifetime mencegah pinjaman hidup lebih lama dari pemilik datanya.
- Anotasi `'a` menjelaskan hubungan antarpinjaman; ia tidak mengubah umur data.
- Elision mengisi lifetime otomatis untuk kasus umum (satu input, atau `&self`).
- Struct yang menyimpan referensi butuh `<'a>`; struct dengan `String` tidak.
- `'static` berarti hidup selama program berjalan, misalnya literal teks.

## Cek pemahaman

1. Mengapa kode ini ditolak?

   ```rust
   let r;
   {
       let teks = String::from("Kopi");
       r = &teks;
   }
   println!("{r}");
   ```

<details>
<summary>Jawaban</summary>

`teks` dibuang di akhir blok, tetapi `r` masih meminjamnya di `println!`. Pinjaman tidak boleh hidup lebih lama dari pemiliknya (`E0597: teks does not live long enough`).

</details>

2. Apa arti `'a` di `fn lebih_panjang<'a>(a: &'a str, b: &'a str) -> &'a str`?

<details>
<summary>Jawaban</summary>

Hasilnya meminjam dari `a` atau `b`, jadi hanya sah selama keduanya masih hidup. Anotasi ini tidak mengubah umur data; ia memberi tahu compiler hubungan antara pinjaman masuk dan pinjaman keluar.

</details>

3. Mengapa `fn kata_pertama(teks: &str) -> &str` tidak perlu menulis `'a`?

<details>
<summary>Jawaban</summary>

Hanya ada satu pinjaman masuk, jadi compiler menyimpulkan bahwa hasilnya meminjam dari `teks`. Aturan ini disebut *lifetime elision*.

</details>

4. Struct `Produk` menyimpan `nama: String`, bukan `nama: &str`. Apa keuntungannya?

<details>
<summary>Jawaban</summary>

Struct menjadi pemilik datanya sendiri, jadi tidak perlu anotasi lifetime dan bisa hidup selama apa pun, misalnya dikembalikan dari fungsi service atau dikirim ke template. Struct dengan `&str` harus ditulis `Produk<'a>` dan tidak boleh hidup lebih lama dari teks yang dipinjamnya.

</details>
