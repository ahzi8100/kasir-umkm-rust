# A4 — Ownership

**Tujuan:** memahami ownership, konsep yang membuat Rust berbeda dari bahasa lain.
Rust tidak punya *garbage collector*, tetapi juga tidak meminta Anda membebaskan
memori sendiri. Aturan kepemilikan yang dicek compiler menggantikan keduanya.
Bab ini yang paling menantang di Bagian A; luangkan waktu, dan jalankan contohnya
sambil membaca.

Contoh: `latihan-rust/examples/a04_ownership.rs`
(`cargo run --example a04_ownership`).

## Dua tempat menyimpan data: stack dan heap

Sebelum membahas aturan, kita perlu tahu di mana data disimpan saat program
berjalan. Ada dua tempat.

**Stack** adalah tumpukan kotak berukuran tetap. Setiap fungsi yang dipanggil
mendapat satu bagian stack untuk variabel lokalnya, dan bagian itu dibuang
otomatis begitu fungsinya selesai. Stack sangat cepat, tetapi ukuran setiap data
di dalamnya harus diketahui saat kompilasi. `i64` selalu 8 byte, `bool` selalu
1 byte, jadi keduanya disimpan utuh di stack.

**Heap** adalah gudang untuk data yang ukurannya baru diketahui saat program
berjalan, atau bisa berubah. Teks yang diketik kasir di form bisa 3 huruf, bisa
300. Program meminta ruang di heap saat berjalan, dan ruang itu harus
dikembalikan saat tidak dipakai lagi.

`String` memakai keduanya. Di stack ada tiga angka kecil: penunjuk (*pointer*) ke
heap, panjang teks, dan kapasitas ruang yang sudah dipesan. Huruf-hurufnya
sendiri ada di heap.

```text
let a = String::from("Teh botol");

   STACK (variabel a)                HEAP
  +------------------+             +---+---+---+---+---+---+---+---+---+
  | ptr  ------------+-----------> | T | e | h |   | b | o | t | o | l |
  | len = 9          |             +---+---+---+---+---+---+---+---+---+
  | cap = 9          |
  +------------------+
```

Pertanyaan besarnya: **siapa yang mengembalikan ruang heap itu, dan kapan?**

- Di C, programmer memanggil `free` sendiri. Lupa memanggil berarti memori bocor;
  memanggil dua kali membuat program rusak.
- Di Java, Go, Python, dan JavaScript, *garbage collector* sesekali memeriksa
  memori mana yang tidak dipakai lagi. Mudah, tetapi ada biaya saat program
  berjalan.
- Di Rust, jawabannya adalah **pemilik**. Saat pemilik selesai, ruang heap-nya
  langsung dikembalikan. Compiler memastikan setiap data heap punya tepat satu
  pemilik, sehingga ruang itu dikembalikan tepat satu kali.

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
fn main() {
    // Move: pemilik String berpindah.
    let a = String::from("Teh botol");
    let b = a;
    // println!("{a}"); // error[E0382]: borrow of moved value: `a`
    println!("b = {b}");
    // ...
}
```

`let b = a;` tidak menyalin huruf-hurufnya. Yang disalin hanya tiga angka di
stack, lalu kepemilikan **berpindah** (*move*) ke `b`, dan `a` dianggap kosong:

```text
   STACK                               HEAP
  +------------------+
  | a: (tidak sah)   |
  +------------------+
  +------------------+             +---------------+
  | b: ptr ----------+-----------> |  "Teh botol"  |
  |    len = 9       |             +---------------+
  |    cap = 9       |
  +------------------+
```

Mengapa `a` harus dianggap kosong? Jika `a` dan `b` sama-sama pemilik, keduanya
akan membebaskan ruang heap yang sama saat selesai: dua kali. Rust mencegahnya
saat kompilasi.

## Membaca pesan error ownership

Cara membaca pesan error sudah dikenalkan di bab [A1](A01-persiapan.md). Pesan
error ownership biasanya lebih kaya, karena menceritakan *urutan kejadian*. Hapus
`//` di depan `println!("{a}");` pada contoh, lalu jalankan
`cargo run --example a04_ownership`. Compiler menolak dengan pesan ini:

```text
error[E0382]: borrow of moved value: `a`
 --> src/main.rs:4:16
  |
2 |     let a = String::from("Teh botol");
  |         - move occurs because `a` has type `String`, which does not implement the `Copy` trait
3 |     let b = a;
  |             - value moved here
4 |     println!("{a}");
  |                ^ value borrowed here after move
  |
help: consider cloning the value if the performance cost is acceptable
  |
3 |     let b = a.clone();
  |              ++++++++

For more information about this error, try `rustc --explain E0382`.
```

(Nama file dan nomor baris di komputer Anda akan berbeda.) Cara membacanya dari
atas ke bawah:

1. **Baris pertama** adalah ringkasannya: kode error `E0382` dan artinya, "nilai
   `a` dipinjam setelah dipindahkan".
2. **`-->`** menunjuk file, baris, dan kolom tempat masalah ketahuan.
3. **Potongan kode bergaris** menceritakan urutan kejadiannya. Tanda `-` adalah
   keterangan: di baris 2 `a` dibuat (dan karena `String` tidak `Copy`, ia akan
   berpindah), di baris 3 nilainya berpindah. Tanda `^` adalah tempat error-nya:
   di baris 4 `a` dipakai lagi.
4. **`help:`** adalah saran perbaikan. Tanda `+` menunjukkan teks yang
   disarankan untuk ditambahkan.
5. **`rustc --explain E0382`** menampilkan penjelasan panjang beserta contoh.

Saran compiler bukan satu-satunya jalan. Ada tiga perbaikan, dan pilihannya
tergantung maksud Anda:

```rust
fn main() {
    let a = String::from("Teh botol");
    let b = &a; // pinjam, bukan pindah
    println!("{a}");
    println!("{b}");
}
```

- **Pinjam** (`&a`, dibahas di bawah): `b` hanya melihat teks milik `a`. Tidak
  ada salinan. Ini pilihan yang paling sering tepat.
- **Clone** (`a.clone()`): `b` mendapat salinannya sendiri di heap. Pakai jika
  memang butuh dua teks yang terpisah.
- **Pakai `b` saja**: jika `a` memang tidak perlu lagi setelah dipindahkan,
  hapus pemakaian `a`.

Biasakan membaca seluruh pesan error, bukan hanya baris pertamanya. Compiler Rust
terkenal dengan pesan error yang menjelaskan *mengapa*, dan sering kali sudah
memberi tahu perbaikannya.

## Clone dan Copy

```rust
// latihan-rust/examples/a04_ownership.rs
fn main() {
    // ...
    // Clone: salinan baru di memori; keduanya tetap bisa dipakai.
    let c = b.clone();
    println!("b = {b}, c = {c}");

    // Tipe kecil seperti i64 disalin otomatis (Copy), tidak berpindah.
    let x = 5_000;
    let y = x;
    println!("x = {x}, y = {y}");
    // ...
}
```

- `.clone()` membuat salinan lengkap, termasuk ruang heap baru. Sengaja ditulis
  eksplisit, agar terlihat bahwa ada biaya menyalin.
- Angka, `bool`, `char`, dan tuple berisi tipe-tipe itu bersifat **Copy**:
  seluruh datanya ada di stack dan ukurannya kecil, jadi menyalinnya murah dan
  tidak ada ruang heap yang bisa dibebaskan dua kali. Karena itu `x` tetap bisa
  dipakai setelah `let y = x;`.

## Fungsi juga memindahkan

```rust
// latihan-rust/examples/a04_ownership.rs
fn cetak_nama(nama: String) {
    println!("nama: {nama}");
} // `nama` dibuang (drop) di sini, karena fungsi ini pemiliknya.

fn main() {
    // ...
    // Memindahkan ke fungsi.
    cetak_nama(c);
    // println!("{c}"); // error: `c` sudah dipindahkan ke cetak_nama
    // ...
}
```

Memberikan `String` ke fungsi memindahkan kepemilikannya, persis seperti
`let b = a;`. Begitu `cetak_nama` selesai, parameternya keluar scope dan teksnya
dibuang. Sering kali fungsi hanya perlu *melihat* datanya. Untuk itu ada
borrowing.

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

fn main() {
    // ...
    // Meminjam dengan &: pemilik tetap b.
    println!("panjang b: {}", panjang(&b));

    // Meminjam untuk mengubah dengan &mut.
    let mut nama = String::from("Gula");
    tambah_tanda(&mut nama);
    println!("nama: {nama}");
    // ...
}
```

**Referensi** (`&`) adalah pinjaman: boleh membaca, tetapi bukan pemilik.
`&b` di pemanggil dan `&String` di tanda tangan fungsi harus sama-sama ditulis;
Rust tidak meminjamkan diam-diam. `&mut` adalah pinjaman yang boleh mengubah,
dan variabel aslinya harus dideklarasikan `let mut`.

Aturan peminjaman:

- Boleh **banyak** pinjaman baca (`&T`) sekaligus, **atau**
- **satu** pinjaman ubah (`&mut T`), tetapi tidak keduanya pada saat yang sama.

```rust
// latihan-rust/examples/a04_ownership.rs
fn main() {
    // ...
    let r1 = &nama;
    let r2 = &nama;
    println!("{r1} dan {r2}");
    // let r3 = &mut nama; // error[E0502] jika r1/r2 masih dipakai sesudahnya
    // ...
}
```

Mengapa? Jika satu bagian kode mengubah data sementara bagian lain sedang
membacanya, yang membaca bisa melihat data setengah berubah. Aturan ini mencegah
*data race* bahkan sebelum program dijalankan, dan menjadi dasar keamanan
konkurensi di bab [A11](A11-async-dan-konkurensi.md).

Pelanggarannya terlihat seperti ini:

```text
error[E0502]: cannot borrow `nama` as mutable because it is also borrowed as immutable
 --> src/main.rs:4:14
  |
3 |     let r1 = &nama;
  |              ----- immutable borrow occurs here
4 |     let r3 = &mut nama;
  |              ^^^^^^^^^ mutable borrow occurs here
5 |     r3.push_str(" *");
6 |     println!("{r1}");
  |                -- immutable borrow later used here
```

Ketiga keterangan bercerita: pinjaman baca dimulai di baris 3, pinjaman ubah
diminta di baris 4, padahal pinjaman baca masih dipakai di baris 6. Kuncinya ada
di kata **"later used here"**: sebuah pinjaman dianggap selesai setelah
pemakaian terakhirnya, bukan di akhir blok. Jadi perbaikannya cukup menyelesaikan
pemakaian `r1` sebelum meminjam untuk mengubah:

```rust
fn main() {
    let mut nama = String::from("Gula");
    let r1 = &nama;
    println!("{r1}"); // pemakaian terakhir r1
    let r3 = &mut nama; // boleh: r1 tidak dipakai lagi sesudah ini
    r3.push_str(" *");
    println!("{nama}");
}
```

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

fn main() {
    // ...
    // String (dimiliki, bisa tumbuh) dan &str (pinjaman teks).
    let teks: String = String::from("Mi instan goreng");
    let kata: &str = kata_pertama(&teks);
    println!("kata pertama: {kata}");

    // Literal teks adalah &str yang hidup selama program berjalan.
    let literal: &str = "Kopi susu";
    println!("{}", kata_pertama(literal));

    // Slice array.
    let nominal = [20_000, 50_000, 100_000];
    let dua_pertama: &[i32] = &nominal[..2];
    println!("{dua_pertama:?}");
}
```

Tentang `kata_pertama`: `teks.find(' ')` mencari posisi spasi pertama. Karena
spasinya bisa saja tidak ada, hasilnya bukan angka biasa, melainkan `Some(posisi)`
jika ketemu atau `None` jika tidak. `match` (bab [A3](A03-fungsi-dan-alur.md))
memilih cabang sesuai hasil itu. Tipe di balik `Some` dan `None` bernama
`Option`, dan dibahas lengkap di bab [A5](A05-struct-dan-enum.md). Untuk sekarang
cukup baca `Some(x)` sebagai "ada, nilainya x" dan `None` sebagai "tidak ada".

| | `String` | `&str` |
| --- | --- | --- |
| Kepemilikan | memiliki teksnya | meminjam teks milik orang lain |
| Bisa bertambah | ya (`push_str`) | tidak |
| Contoh | isian form, data dari database | literal `"Teh"`, potongan teks |

- `&teks[..posisi]` adalah **slice**: pinjaman atas sebagian teks, tanpa
  menyalin. `..posisi` berarti "dari awal sampai sebelum `posisi`". Hal yang sama
  berlaku untuk array dan `Vec`: `&nominal[..2]` bertipe `&[i32]`.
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

- Data berukuran tetap ada di stack; data yang bisa tumbuh (`String`, `Vec`)
  menyimpan isinya di heap.
- Setiap nilai punya satu pemilik; nilai dibuang saat pemiliknya keluar scope.
- Assignment dan pemanggilan fungsi memindahkan (*move*) tipe seperti `String`;
  tipe kecil (`i64`, `bool`) disalin (*Copy*).
- `.clone()` membuat salinan dengan biaya yang terlihat.
- `&T` untuk meminjam baca (boleh banyak), `&mut T` untuk meminjam ubah (hanya
  satu). Pinjaman berakhir setelah pemakaian terakhirnya.
- Parameter teks pakai `&str`; field teks pakai `String`.
- Baca seluruh pesan error: ringkasan, `-->`, keterangan bergaris, lalu `help:`.

## Cek pemahaman

1. Setelah `let b = a;`, mengapa `a` tidak bisa dipakai lagi jika `a` bertipe
   `String`, tetapi tetap bisa dipakai jika `a` bertipe `i64`?

<details>
<summary>Jawaban</summary>

`String` menyimpan teksnya di heap. Jika `a` dan `b` sama-sama dianggap pemilik,
ruang heap itu akan dibebaskan dua kali, jadi kepemilikan berpindah ke `b`. `i64`
seluruhnya ada di stack dan bersifat `Copy`: `let b = a;` membuat salinan
lengkap, dan keduanya tetap sah.

</details>

2. Fungsi `fn cetak(teks: String)` dipanggil dengan `cetak(nama);`. Apa yang
   terjadi pada `nama` sesudahnya? Bagaimana mengubah fungsinya agar `nama` tetap
   bisa dipakai?

<details>
<summary>Jawaban</summary>

`nama` berpindah ke parameter `teks` dan dibuang saat `cetak` selesai, jadi
`nama` tidak bisa dipakai lagi. Ubah fungsinya menjadi `fn cetak(teks: &str)`
dan panggil dengan `cetak(&nama);`. Fungsi hanya meminjam, dan pemiliknya tetap
`nama`.

</details>

3. Mengapa kode ini ditolak, dan bagaimana memperbaikinya tanpa `clone`?

   ```rust
   let mut daftar = vec![1, 2];
   let pertama = &daftar[0];
   daftar.push(3);
   println!("{pertama}");
   ```

<details>
<summary>Jawaban</summary>

`pertama` adalah pinjaman baca atas `daftar`, dan masih dipakai di `println!`.
`push` butuh pinjaman ubah (`&mut daftar`) di antaranya; dua jenis pinjaman itu
tidak boleh tumpang tindih. Ini bukan aturan yang mengada-ada: `push` bisa
memindahkan isi `Vec` ke tempat lain di heap, sehingga `pertama` akan menunjuk ke
memori yang sudah tidak berlaku. Perbaikannya: pindahkan `println!("{pertama}");`
ke sebelum `daftar.push(3);`, atau salin nilainya dengan `let pertama = daftar[0];`
(angka bersifat `Copy`).

</details>

4. Mengapa parameter fungsi sebaiknya `&str`, bukan `&String`?

<details>
<summary>Jawaban</summary>

`&str` menerima lebih banyak jenis teks: pinjaman `String` (`&nama`), literal
(`"Teh"`), dan potongan teks (`&nama[..3]`). `&String` hanya menerima pinjaman
`String`. Karena itu clippy menyarankan `&str`.

</details>

5. Saat menjalankan `let nama = String::from("Kopi");`, apa yang disimpan di
   stack dan apa yang disimpan di heap? Kapan ruang heap-nya dibebaskan?

<details>
<summary>Jawaban</summary>

Di stack: penunjuk ke heap, panjang (4), dan kapasitas. Di heap: huruf
`K`, `o`, `p`, `i`. Ruang heap dibebaskan saat pemiliknya (`nama`, atau variabel
lain yang menerima kepemilikan darinya) keluar dari scope.

</details>
