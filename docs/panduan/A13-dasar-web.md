# A13 — Dasar web dan database

**Tujuan:** memahami cara kerja aplikasi web dan database, sebelum menulisnya
dengan Rust di bagian B. Bab ini hampir tidak berisi Rust. Isinya hal-hal yang
dianggap sudah diketahui oleh bab B: HTTP, form, cookie, HTML dari server, htmx,
SQL, transaksi database, dan migrasi. Jika Anda sudah pernah membuat aplikasi web
dengan bahasa lain, cukup baca sekilas dan kerjakan cek pemahaman di akhir.

Bab ini tidak punya contoh di `latihan-rust`. Sebagai gantinya, ada perintah
yang bisa dicoba langsung pada proyek kasir yang sedang berjalan.

## Gambaran besar

```text
  BROWSER                      SERVER (program Rust kita)          DATABASE
 +-----------+   request      +------------------------------+    +------------+
 | halaman   | -------------> | router -> handler -> service | -> | PostgreSQL |
 | HTML      | <------------- |          template HTML       | <- | tabel-tabel|
 +-----------+   respons      +------------------------------+    +------------+
```

1. Pengguna mengeklik tautan atau menekan tombol. Browser mengirim **request**
   ke server.
2. Server mencocokkan alamatnya dengan daftar rute (*router*), lalu memanggil
   fungsi yang tepat (*handler*).
3. Handler meminta data lewat *service*, dan service menjalankan perintah SQL ke
   database.
4. Handler mengisi template HTML dengan data itu, lalu mengirimnya kembali
   sebagai **respons**.
5. Browser menampilkan HTML itu.

Setiap klik mengulang siklus ini. Server tidak "mengingat" pengguna di antara dua
request; cara mengingatnya dibahas di bagian cookie.

## HTTP: request dan respons

Browser dan server berbicara dengan bahasa bernama **HTTP**. Bentuknya teks biasa.
Saat kasir menekan tombol **Masuk** di halaman login, browser mengirim kira-kira:

```text
POST /login HTTP/1.1
Host: localhost:3000
Content-Type: application/x-www-form-urlencoded
Origin: http://localhost:3000
Cookie: ...

username=kasir1&password=contoh-sandi
```

- **Baris pertama**: *metode* (`POST`), *path* (`/login`), dan versi HTTP.
- **Header**: pasangan `Nama: nilai` berisi keterangan tambahan.
- **Baris kosong**, lalu **body**: isi yang dikirim, di sini isian form.

Server menjawab dengan respons:

```text
HTTP/1.1 303 See Other
Location: /
Set-Cookie: sesi=3f9a...; HttpOnly; SameSite=Lax; Path=/
Content-Length: 0
```

- **Baris pertama**: *kode status* (`303`) dan artinya.
- **Header**: `Location` menyuruh browser membuka `/`, dan `Set-Cookie` menitipkan
  cookie (dibahas di bawah).
- **Body**: kosong di sini. Untuk halaman biasa, body-nya berisi HTML.

Anda bisa melihat percakapan ini sendiri. Di browser, buka *Developer Tools*
(F12), tab **Network**, lalu muat ulang halaman. Atau dari terminal, saat server
kasir menyala:

```bash
curl -i http://localhost:3000/login
```

`-i` menampilkan baris status dan header respons sebelum body-nya.

## Metode: `GET` dan `POST`

| Metode | Dipakai untuk | Contoh di proyek kasir |
| --- | --- | --- |
| `GET` | **membaca**: membuka halaman, mencari | `GET /produk?q=teh` |
| `POST` | **mengubah** data: menyimpan, menghapus, membayar | `POST /produk`, `POST /kasir/bayar` |

Aturannya penting:

- `GET` tidak boleh mengubah data. Browser bebas mengulang `GET` (tombol muat
  ulang, prefetch, mesin pencari), dan alamatnya bisa disimpan sebagai bookmark.
- Semua perubahan memakai `POST`, bahkan "hapus" dan "logout". HTML biasa hanya
  mengenal `GET` dan `POST`, jadi proyek ini tidak memakai `PUT` atau `DELETE`.

**Post/Redirect/Get.** Setelah `POST` berhasil, server tidak langsung membalas
dengan halaman HTML, melainkan dengan status `303` dan header `Location`. Browser
lalu membuka alamat itu dengan `GET`. Tanpa pola ini, menekan *refresh* setelah
menyimpan produk akan mengirim form yang sama sekali lagi, dan produknya tersimpan
dua kali. Di proyek kasir, pola ini ditulis lewat fungsi `arahkan` ([B3](B03-produk.md)).

## Alamat: path, parameter path, dan query string

```text
http://localhost:3000/produk/12/ubah
                     \_____________/
                         path

http://localhost:3000/produk?q=teh&halaman=2
                     \_____/ \_____________/
                       path    query string
```

- **Parameter path**: bagian path yang berubah-ubah, misalnya nomor produk.
  Rutenya ditulis `/produk/{id}/ubah`, dan handler menerima `id = 12` lewat
  extractor `Path` ([B3](B03-produk.md)).
- **Query string**: setelah `?`, berupa pasangan `nama=nilai` dipisah `&`.
  Dipakai untuk pencarian, filter, dan nomor halaman. Handler menerimanya lewat
  extractor `Query`.

Karakter khusus di dalam nilai dikodekan: spasi menjadi `+` atau `%20`, dan `&`
menjadi `%26`. Browser dan axum mengurus pengodean ini secara otomatis.

## Kode status

Tiga digit di baris pertama respons memberi tahu hasilnya. Angka pertama
menunjukkan golongannya: `2xx` berhasil, `3xx` pindah alamat, `4xx` kesalahan
dari sisi pengirim, `5xx` kesalahan di server.

| Kode | Arti | Di proyek kasir |
| --- | --- | --- |
| `200 OK` | berhasil | hampir semua halaman |
| `303 See Other` | buka alamat lain dengan `GET` | setelah `POST` berhasil, dan saat belum login |
| `400 Bad Request` | request tidak bisa dibaca | `/transaksi/abc` (bukan angka) |
| `403 Forbidden` | dikenali, tetapi tidak berhak | kasir membuka `/pengguna` |
| `404 Not Found` | tidak ada | produk yang tidak ada |
| `405 Method Not Allowed` | metode salah | `POST /dasbor` |
| `413 Payload Too Large` | body terlalu besar | form di atas 64 KB ([B7](B07-keamanan.md)) |
| `422 Unprocessable Entity` | isian tidak valid | harga kosong, password salah |
| `429 Too Many Requests` | terlalu sering | login gagal 5 kali ([B7](B07-keamanan.md)) |
| `500 Internal Server Error` | kesalahan di server | database mati |
| `503 Service Unavailable` | server tidak bisa melayani sekarang | proses terlalu lama |

## Header yang sering ditemui

| Header | Arah | Guna |
| --- | --- | --- |
| `Content-Type` | keduanya | jenis isi body: `text/html`, `text/css`, `application/x-www-form-urlencoded` |
| `Location` | respons | alamat tujuan untuk status `3xx` |
| `Set-Cookie` | respons | menitipkan cookie ke browser |
| `Cookie` | request | mengirim balik cookie yang dititipkan |
| `Origin` | request | situs asal form; dipakai untuk menolak form dari situs lain ([B2](B02-login.md)) |
| `HX-Request` | request | dikirim htmx; server tahu cukup membalas potongan HTML |
| `Content-Security-Policy` | respons | batasan keamanan untuk browser ([B7](B07-keamanan.md)) |

## Form HTML

Form adalah cara utama pengguna mengirim data:

```html
<form method="post" action="/produk">
  <input name="nama" value="Teh botol">
  <input name="harga_jual" value="5000">
  <button>Simpan</button>
</form>
```

Saat tombol ditekan, browser mengirim `POST /produk` dengan body:

```text
nama=Teh+botol&harga_jual=5000
```

- Yang dikirim adalah atribut `name`, bukan label yang terlihat. Di sisi Rust,
  field struct form harus bernama sama persis (`nama`, `harga_jual`), lalu axum
  mengisinya lewat extractor `Form` dan `serde::Deserialize` ([B2](B02-login.md)).
- Semua nilai dikirim sebagai **teks**. "5000" baru menjadi angka setelah dibaca
  di server. Karena itu input harga diterima sebagai `String` lalu diubah dengan
  `parse_rupiah`, agar "5.000" atau "Rp5.000" juga bisa diterima dengan pesan
  error yang jelas.
- Checkbox yang **tidak** dicentang tidak dikirim sama sekali. Field-nya di Rust
  memakai `Option` atau nilai bawaan.
- Validasi di browser (`required`, `min`) hanya membantu pengguna. Siapa pun bisa
  mengirim request tanpa browser, jadi server **selalu** memeriksa ulang.

## Cookie dan sesi: cara server mengingat pengguna

HTTP tidak punya ingatan: setiap request berdiri sendiri. Supaya pengguna tidak
perlu login di setiap klik, dipakai **cookie**.

1. Login berhasil. Server membuat **sesi**: sebuah token acak yang panjang.
   Hash token itu disimpan di tabel `sesi` bersama `pengguna_id` dan waktu
   kedaluwarsanya.
2. Server mengirim token itu lewat header `Set-Cookie: sesi=<token>`.
3. Browser menyimpannya, lalu menyertakan `Cookie: sesi=<token>` di **setiap**
   request berikutnya ke situs yang sama.
4. Untuk setiap request, server menghitung hash token dari cookie, lalu
   mencarinya di tabel `sesi`. Jika ada dan belum kedaluwarsa, server tahu siapa
   penggunanya.
5. Logout menghapus baris sesi di database dan meminta browser menghapus
   cookie-nya.

Atribut cookie sesi di proyek ini:

- **`HttpOnly`**: JavaScript di halaman tidak bisa membaca cookie ini. Jika ada
  skrip jahat yang lolos, ia tidak bisa mencuri sesi.
- **`SameSite=Lax`**: cookie tidak ikut terkirim saat situs lain mengirim form
  `POST` ke aplikasi kita.
- **`Secure`** (di produksi): cookie hanya dikirim lewat HTTPS.

Database hanya menyimpan *hash* token, bukan token aslinya. Orang yang bisa
membaca tabel `sesi` tetap tidak bisa memakai sesi orang lain. Rinciannya ada di
[B2](B02-login.md).

## HTML dibuat di server, htmx untuk bagian halaman

Ada dua gaya membuat aplikasi web:

- **Server membuat HTML** lengkap untuk setiap halaman. Browser tinggal
  menampilkan. Ini gaya yang dipakai proyek kasir.
- **Aplikasi JavaScript di browser** (React, Vue, dan sejenisnya) meminta data
  JSON dari server, lalu membuat tampilannya sendiri.

Gaya pertama jauh lebih sederhana: satu bahasa untuk logika, tanpa proses build
JavaScript. Kekurangannya, setiap klik memuat ulang seluruh halaman. Untuk layar
kasir yang harus terasa cepat, kekurangan itu ditutup oleh **htmx**.

**Template.** HTML dibuat dari template Askama: file HTML dengan tempat kosong
yang diisi data dari struct Rust.

```html
<td>{{ p.nama }}</td>
<td>{{ p.harga_jual|rupiah }}</td>
```

Askama otomatis meng-*escape* isi `{{ ... }}`: nama produk `<b>Teh</b>` tampil
apa adanya sebagai teks, bukan sebagai HTML. Ini mencegah *XSS*, yaitu
penyisipan skrip lewat data yang diketik pengguna.

**htmx** adalah pustaka JavaScript kecil yang memberi atribut tambahan pada HTML.
Contoh dari kotak pencarian di layar kasir:

```html
<input name="q"
       hx-get="/kasir/cari" hx-trigger="input changed delay:300ms"
       hx-target="#hasil-cari" hx-swap="innerHTML">
```

Bacanya: "setiap isinya berubah dan pengguna berhenti mengetik selama 300 ms,
kirim `GET /kasir/cari?q=...`, lalu taruh HTML balasannya di dalam elemen
`#hasil-cari`".

| Atribut | Arti |
| --- | --- |
| `hx-get`, `hx-post` | kirim request ke alamat ini |
| `hx-trigger` | kapan request dikirim (bawaan: klik untuk tombol, submit untuk form) |
| `hx-target` | elemen mana yang diganti dengan balasannya |
| `hx-swap` | cara mengganti: `innerHTML` (isinya saja) atau `outerHTML` (seluruh elemen) |
| `hx-confirm` | minta konfirmasi dulu |

Server membalas request htmx dengan **potongan** HTML (*partial*), misalnya
hanya baris-baris hasil pencarian. Template partial di proyek ini diberi nama
berawalan garis bawah, misalnya `_hasil_cari.html`. htmx menandai request-nya
dengan header `HX-Request`, sehingga satu handler bisa membalas halaman lengkap
untuk browser biasa dan potongan untuk htmx ([B3](B03-produk.md)).

## SQL: berbicara dengan database

Data disimpan di **PostgreSQL** dalam bentuk **tabel**: baris dan kolom, seperti
lembar spreadsheet yang setiap kolomnya punya tipe tetap. Perintahnya ditulis
dalam bahasa **SQL**.

Untuk mencoba perintah-perintah di bawah, buka konsol database proyek kasir
(database harus menyala, lihat [B1](B01-fondasi.md)):

```bash
docker compose exec db psql -U kasir -d kasir
```

Ketik perintah SQL diakhiri `;`, lalu Enter. `\dt` menampilkan daftar tabel,
`\d produk` menampilkan kolom tabel `produk`, dan `\q` keluar.

### Membuat tabel

```sql
-- migrations/0003_produk_stok.sql
CREATE TABLE produk (
    id              BIGSERIAL PRIMARY KEY,
    kategori_id     BIGINT REFERENCES kategori (id) ON DELETE SET NULL,
    nama            TEXT NOT NULL,
    harga_jual      BIGINT NOT NULL CHECK (harga_jual > 0),
    stok            INTEGER NOT NULL DEFAULT 0 CHECK (stok >= 0),
    aktif           BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

(Diringkas; tabel aslinya punya beberapa kolom lagi, seperti `barcode`,
`satuan`, `harga_beli`, dan `stok_minimum`.)

- **`PRIMARY KEY`**: kolom pengenal unik setiap baris. `BIGSERIAL` membuat
  angkanya terisi otomatis: 1, 2, 3, dan seterusnya.
- **`REFERENCES kategori (id)`**: *foreign key*. Nilainya harus berupa `id` yang
  ada di tabel `kategori`, atau `NULL`.
- **`NOT NULL`**: wajib diisi. Kolom tanpa `NOT NULL` boleh `NULL` (kosong), dan
  di Rust menjadi `Option`.
- **`CHECK`**: aturan yang dijaga database sendiri. Stok tidak akan pernah negatif,
  bahkan jika ada bug di kode Rust.
- **Tipe kolom**: `BIGINT` cocok dengan `i64`, `INTEGER` dengan `i32`, `TEXT`
  dengan `String`, `BOOLEAN` dengan `bool`, dan `TIMESTAMPTZ` (waktu dengan zona)
  dengan `DateTime<Utc>`.

### Membaca: `SELECT`

```sql
SELECT id, nama, harga_jual, stok
FROM produk
WHERE aktif AND stok <= 5
ORDER BY stok, nama
LIMIT 20 OFFSET 0;
```

- `SELECT` memilih kolom (`*` berarti semua kolom).
- `WHERE` menyaring baris.
- `ORDER BY` mengurutkan; tambahkan `DESC` untuk urutan terbalik.
- `LIMIT 20 OFFSET 40` mengambil 20 baris setelah melewati 40 baris pertama.
  Inilah cara membuat **paginasi**: halaman ke-3 dengan 20 baris per halaman.

Pencarian teks memakai `ILIKE` (tidak membedakan huruf besar dan kecil) dengan
`%` sebagai "teks apa saja": `WHERE nama ILIKE '%teh%'`.

### Menambah, mengubah, dan menghapus

```sql
INSERT INTO kategori (nama) VALUES ('Minuman') RETURNING id;

UPDATE produk SET harga_jual = 5500, diperbarui_pada = now() WHERE id = 12;

DELETE FROM kategori WHERE id = 3;
```

- `RETURNING id` membuat `INSERT` langsung mengembalikan `id` yang baru dibuat.
- **Selalu periksa `WHERE`** sebelum menjalankan `UPDATE` atau `DELETE`. Tanpa
  `WHERE`, perintah itu mengenai **semua** baris.

### Menggabungkan tabel: `JOIN`

Tabel `produk` hanya menyimpan `kategori_id`. Untuk menampilkan nama kategorinya,
gabungkan dengan tabel `kategori`:

```sql
SELECT p.nama, k.nama AS nama_kategori
FROM produk p
LEFT JOIN kategori k ON k.id = p.kategori_id;
```

- `p` dan `k` adalah nama pendek (*alias*) untuk tabel.
- `JOIN ... ON` memasangkan baris yang kondisinya cocok. `JOIN` biasa hanya
  menyisakan pasangan yang ketemu.
- `LEFT JOIN` menyisakan **semua** baris tabel kiri. Produk tanpa kategori tetap
  muncul, dengan `nama_kategori` berisi `NULL`.
- `AS` memberi nama baru pada kolom hasil.

### Merangkum: `GROUP BY` dan `SUM`

Laporan produk terlaris ([B6](B06-laporan.md)) merangkum banyak baris penjualan
menjadi satu baris per produk:

```sql
SELECT i.produk_id, p.nama, SUM(i.jumlah) AS jumlah
FROM transaksi_item i
JOIN produk p ON p.id = i.produk_id
GROUP BY i.produk_id, p.nama
ORDER BY jumlah DESC
LIMIT 10;
```

`GROUP BY` mengumpulkan baris yang nilainya sama menjadi satu kelompok, lalu
fungsi seperti `SUM`, `COUNT`, dan `MAX` menghitung per kelompok.

### Parameter: jangan pernah merangkai SQL dari input

Di kode Rust, nilai dari pengguna **tidak pernah** disambung ke dalam teks SQL.
Nilainya dikirim terpisah sebagai parameter `$1`, `$2`, dan seterusnya:

```rust
sqlx::query_as::<_, Produk>("SELECT * FROM produk WHERE id = $1")
    .bind(id)
```

Mengapa? Bayangkan teks SQL dirangkai dari isian pencarian, dan seseorang
mengetik `'; DELETE FROM produk; --`. Jika teks itu ikut menjadi bagian perintah,
database akan menjalankannya. Serangan ini disebut **SQL injection**. Dengan
parameter, database selalu menganggap isian sebagai *data*, tidak pernah sebagai
perintah.

### Transaksi database: semua atau tidak sama sekali

Satu pembayaran di kasir terdiri dari beberapa perintah: menyimpan transaksi,
menyimpan setiap item, mengurangi stok setiap produk, mencatat mutasi stok, dan
mengosongkan keranjang. Jika listrik padam di tengah jalan, jangan sampai stok
sudah berkurang tetapi transaksinya tidak tersimpan.

```sql
BEGIN;
INSERT INTO transaksi (...) VALUES (...);
UPDATE produk SET stok = stok - 2 WHERE id = 12;
-- ... perintah lain ...
COMMIT;
```

- Semua perintah di antara `BEGIN` dan `COMMIT` berlaku **bersamaan**, atau tidak
  sama sekali.
- `ROLLBACK` membatalkan semuanya. Jika program berhenti sebelum `COMMIT`,
  database melakukan rollback sendiri.
- Di sqlx, transaksi dimulai dengan `db.begin()`, dan diakhiri `tx.commit()`.
  Jika `tx` dibuang sebelum commit, misalnya karena `?` mengembalikan error,
  transaksi otomatis di-rollback ([B3](B03-produk.md), [B5](B05-kasir.md)).

**Dua kasir di saat yang sama.** Stok teh tinggal 1, dan dua kasir menekan
**Bayar** bersamaan. Keduanya membaca "stok 1", keduanya menganggap cukup, dan
stok menjadi -1. Untuk mencegahnya, baris yang akan diubah dikunci:

```sql
SELECT stok FROM produk WHERE id = 12 FOR UPDATE;
```

`FOR UPDATE` mengunci baris itu sampai transaksi selesai. Transaksi kedua yang
ingin membaca baris yang sama harus menunggu, lalu melihat stok yang sudah
berkurang. Ini serupa dengan `Mutex` di bab [A11](A11-async-dan-konkurensi.md),
tetapi di dalam database.

## Migrasi: riwayat perubahan struktur database

Struktur tabel ikut berkembang bersama kode. Tahap 2 menambah tabel `pengguna`,
tahap 3 menambah `produk`, dan seterusnya. Setiap perubahan ditulis sebagai file
SQL bernomor di folder `migrations/`:

```text
migrations/
  0001_pengaturan.sql
  0002_pengguna_sesi.sql
  0003_produk_stok.sql
  0004_transaksi.sql
```

- Saat server start, sqlx menjalankan file yang **belum pernah** dijalankan di
  database itu, berurutan menurut nomornya, lalu mencatatnya di tabel
  `_sqlx_migrations`.
- File migrasi yang sudah pernah dijalankan **tidak boleh diubah**. sqlx
  menyimpan checksum setiap file dan menolak start jika isinya berbeda. Untuk
  mengubah struktur, buat file migrasi baru.
- Dengan cara ini, database di laptop, di CI, dan di server selalu punya struktur
  yang sama.

## Di proyek kasir

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Rute dan handler | `src/routes/mod.rs`, `src/routes/*.rs` | [B1](B01-fondasi.md) |
| Form dan extractor `Form` | `src/routes/auth.rs` (`LoginForm`) | [B2](B02-login.md) |
| Cookie dan sesi | `src/auth/mod.rs`, `src/services/auth.rs`, tabel `sesi` | [B2](B02-login.md) |
| Parameter path dan query | `src/routes/produk.rs` | [B3](B03-produk.md) |
| `LIMIT`/`OFFSET` dan `JOIN` | `src/services/produk.rs`, fungsi `daftar` | [B3](B03-produk.md) |
| Post/Redirect/Get | fungsi `arahkan` di `src/views.rs` | [B3](B03-produk.md) |
| htmx dan partial | `templates/kasir/`, `templates/produk/_baris.html` | [B3](B03-produk.md), [B5](B05-kasir.md) |
| Transaksi dan `FOR UPDATE` | `src/services/transaksi.rs`, `src/services/stok.rs` | [B5](B05-kasir.md) |
| `GROUP BY` dan `SUM` | `src/services/laporan.rs` | [B6](B06-laporan.md) |
| Migrasi | `migrations/`, `sqlx::migrate!()` di `src/main.rs` | [B1](B01-fondasi.md) |
| Kode status dan header keamanan | `src/error.rs`, `src/routes/mod.rs` | [B7](B07-keamanan.md) |

## Ringkasan

- Browser mengirim request (metode, path, header, body); server membalas respons
  (kode status, header, body).
- `GET` untuk membaca, `POST` untuk mengubah. Setelah `POST` berhasil, alihkan
  dengan `303` (Post/Redirect/Get).
- Form mengirim pasangan `name=nilai` sebagai teks; server selalu memvalidasi
  ulang.
- HTTP tidak punya ingatan; cookie sesi berisi token yang dicocokkan dengan tabel
  `sesi`.
- Server membuat HTML dari template; htmx mengganti sebagian halaman dengan
  potongan HTML dari server.
- SQL: `SELECT`/`INSERT`/`UPDATE`/`DELETE`, `JOIN` untuk menggabungkan tabel,
  `GROUP BY` untuk merangkum, `LIMIT`/`OFFSET` untuk paginasi.
- Input pengguna selalu lewat parameter `$1`, tidak pernah dirangkai ke SQL.
- Transaksi database membuat banyak perintah berlaku bersamaan atau tidak sama
  sekali; `FOR UPDATE` mengunci baris yang akan diubah.
- Struktur database berubah lewat file migrasi baru, tidak pernah dengan
  mengubah migrasi lama.

## Cek pemahaman

1. Mengapa tombol **Hapus kategori** memakai `POST`, bukan tautan biasa
   (`GET /kategori/3/hapus`)?

<details>
<summary>Jawaban</summary>

`GET` hanya untuk membaca, dan browser bebas mengulangnya, misalnya saat memuat
ulang halaman, mengambil halaman lebih awal (*prefetch*), atau dari riwayat.
Tautan hapus dengan `GET` bisa menghapus data tanpa sengaja. Perubahan data
selalu memakai `POST`.

</details>

2. Setelah menyimpan produk baru, server membalas `303 See Other` dengan
   `Location: /produk`. Apa yang terjadi jika server langsung membalas halaman
   daftar produk dengan status `200`?

<details>
<summary>Jawaban</summary>

Halaman terakhir di browser adalah hasil `POST`. Jika pengguna menekan *refresh*,
browser mengirim form yang sama sekali lagi, dan produknya tersimpan dua kali.
Dengan `303`, halaman terakhir adalah hasil `GET /produk`, yang aman dimuat
ulang.

</details>

3. Form berisi `<input name="harga_jual">`. Struct form di Rust punya field
   `harga`. Apa yang terjadi?

<details>
<summary>Jawaban</summary>

Isian tidak masuk ke field mana pun, karena yang dicocokkan adalah atribut
`name`. Jika struct form memakai `#[serde(default)]` seperti `ProdukForm`,
`harga` menjadi teks kosong dan validasi menolaknya dengan pesan "wajib diisi".
Tanpa `#[serde(default)]`, axum menolak request dengan status `422` sebelum
handler berjalan. Nama field dan atribut `name` harus sama persis.

</details>

4. Bagaimana server tahu bahwa request kedua berasal dari pengguna yang sama
   dengan yang tadi login?

<details>
<summary>Jawaban</summary>

Saat login, server mengirim `Set-Cookie: sesi=<token>`. Browser lalu menyertakan
`Cookie: sesi=<token>` di setiap request ke situs itu. Server mencari token
tersebut di tabel `sesi` (dalam bentuk hash) untuk mengetahui penggunanya dan
memastikan sesinya belum kedaluwarsa.

</details>

5. Apa bahayanya membuat query dengan
   `format!("SELECT * FROM produk WHERE nama ILIKE '%{q}%'")`?

<details>
<summary>Jawaban</summary>

Isian `q` menjadi bagian perintah SQL. Penyerang bisa mengetik tanda kutip dan
perintah tambahan (*SQL injection*), misalnya untuk membaca tabel lain atau
menghapus data. Kirim nilainya sebagai parameter: `... WHERE nama ILIKE $1`
dengan `.bind(pola)`.

</details>

6. Pembayaran sudah menyimpan baris `transaksi`, lalu gagal saat mengurangi stok
   karena stok kurang. Apa yang terjadi pada baris `transaksi` itu?

<details>
<summary>Jawaban</summary>

Baris itu ikut batal. Semua perintah pembayaran berjalan di dalam satu transaksi
database. Error membuat transaksi tidak pernah di-commit, sehingga database
melakukan rollback dan tidak ada perubahan yang tersisa.

</details>

7. Anda ingin menambah kolom `merek` ke tabel `produk`, padahal
   `0003_produk_stok.sql` sudah dijalankan. Apa yang harus dilakukan?

<details>
<summary>Jawaban</summary>

Buat file migrasi baru, misalnya `migrations/0005_merek_produk.sql`, berisi
`ALTER TABLE produk ADD COLUMN merek TEXT NOT NULL DEFAULT '';`. Jangan mengubah
`0003`: sqlx akan menolak start karena checksum-nya berbeda, dan database lain
yang sudah menjalankan `0003` tidak akan pernah mendapat kolom itu.

</details>
