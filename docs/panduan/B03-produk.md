# B3 — Kategori dan produk (tag `tahap-3`)

Di tahap ini pemilik bisa mengelola katalog: kategori, produk, harga, dan stok
awal. Kita juga membuat fondasi terpenting untuk tahap berikutnya: fungsi
`ubah_stok`, satu-satunya pintu untuk mengubah stok.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-3
cargo run
docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
```

- Menu **Produk** menampilkan 25 produk demo. Mengetik di kotak cari memperbarui
  tabel tanpa memuat ulang halaman.
- **Tambah produk** dengan barcode yang sudah dipakai → pesan ramah di bawah field.
- **Ubah** produk tidak bisa mengubah stok.
- **Kelola kategori**: menghapus kategori membuat produknya "Tanpa kategori".

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| `Vec` dan iterator (`map`, `filter`, `collect`, `find`) | `Paginasi::baru`, `JenisMutasi::from_str` | [A7](A07-koleksi-dan-iterator.md) |
| `String` dibanding `&str` | `normalisasi_barcode(Option<&str>) -> Option<String>` | [A4](A04-ownership.md) |
| Struct form dengan `Deserialize` | `ProdukForm` | [A5](A05-struct-dan-enum.md) |
| Validasi `Result<DataBersih, Vec<ErrorField>>` | `ProdukForm::validasi` | [A6](A06-error.md) |
| Transaksi database dan pinjaman `&mut` | `services::produk::buat`, `ubah_stok` | [A4](A04-ownership.md), [A10](A10-lifetime.md) |
| Generic sederhana | `Halaman<T>` | [A8](A08-trait-dan-generic.md) |
| `Option` dan kombinator (`map`, `filter`, `then`) | `normalisasi_barcode`, `Paginasi::baru` | [A5](A05-struct-dan-enum.md) |

## Langkah membangun ulang

### 1. Migrasi `0003_produk_stok.sql`

Salin tabel `kategori`, `produk`, dan `mutasi_stok` dari bagian 7 dokumen
perancangan. Perhatikan constraint yang menjadi pengaman terakhir:
`stok >= 0`, `harga_jual > 0`, `barcode UNIQUE`, dan `jumlah <> 0` di mutasi.
`kategori_id ... ON DELETE SET NULL` membuat produk otomatis "Tanpa kategori"
saat kategorinya dihapus, tanpa kode Rust tambahan.

### 2. `ubah_stok`: satu pintu untuk stok

```rust
// src/services/stok.rs
pub async fn ubah_stok(
    tx: &mut Transaction<'_, Postgres>,
    produk_id: i64,
    jumlah: i32,
    jenis: JenisMutasi,
    transaksi_id: Option<i64>,
    pengguna_id: i64,
    catatan: &str,
) -> Result<i32, AppError> {
    // ...
    let stok_setelah: Option<i32> = sqlx::query_scalar(
        "UPDATE produk
         SET stok = stok + $1, diperbarui_pada = now()
         WHERE id = $2 AND stok + $1 >= 0
         RETURNING stok",
    )
    .bind(jumlah)
    .bind(produk_id)
    .fetch_optional(&mut **tx)
    .await?;
```

Tiga hal penting:

1. **Parameter `tx: &mut Transaction`**, bukan `&PgPool`. Fungsi ini tidak bisa
   dipanggil di luar transaksi; compiler yang menjaganya. Jika langkah lain di
   transaksi yang sama gagal, perubahan stok dan mutasinya ikut dibatalkan.
2. **Update bersyarat** `WHERE ... AND stok + $1 >= 0`. Pemeriksaan dan perubahan
   terjadi dalam satu perintah SQL. Jika dua kasir menjual barang terakhir pada
   detik yang sama, PostgreSQL mengunci baris itu, dan hanya satu yang berhasil.
   Jika kita memakai pola "SELECT stok, cek di Rust, lalu UPDATE", keduanya bisa
   lolos pemeriksaan sebelum salah satu sempat mengubah stok.
3. **`&mut **tx`**: `tx` adalah `&mut Transaction`. Satu `*` membuka referensinya
   menjadi `Transaction`, `*` kedua memakai `Deref` untuk mendapat koneksi di
   dalamnya, lalu `&mut` meminjamnya lagi untuk sqlx. Di fungsi yang memiliki
   `tx` langsung (bukan referensi), cukup `&mut *tx`.

Jika tidak ada baris yang kembali, fungsi mencari nama produk untuk pesan
`Konflik("Stok <nama> tidak cukup")`, atau `TidakDitemukan` jika produknya tidak ada.

### 3. Membuat produk dengan stok awal

```rust
// src/services/produk.rs
let mut tx = db.begin().await?;

let id: i64 = sqlx::query_scalar(
    "INSERT INTO produk (kategori_id, barcode, nama, satuan, harga_jual, harga_beli, stok_minimum)
     VALUES ($1, $2, $3, $4, $5, $6, $7)
     RETURNING id",
)
// ... bind ...
.fetch_one(&mut *tx)
.await
.map_err(terjemahkan_error)?;

if stok_awal > 0 {
    stok::ubah_stok(&mut tx, id, stok_awal, JenisMutasi::StokAwal, None, pengguna_id, "Stok awal")
        .await?;
}

tx.commit().await?;
```

Produk dibuat dengan stok 0, lalu stok awal masuk lewat `ubah_stok`. Dengan
begitu berlaku invarian: `produk.stok` selalu sama dengan jumlah seluruh
`mutasi_stok.jumlah`. Jika fungsi kembali lebih awal karena `?`, `tx` di-*drop*
tanpa `commit()`, dan sqlx otomatis melakukan rollback.

### 4. Pesan ramah untuk pelanggaran constraint

```rust
// src/services/produk.rs
fn terjemahkan_error(error: sqlx::Error) -> AppError {
    if adalah_pelanggaran_unik(&error) {
        AppError::Konflik("Barcode sudah dipakai produk lain".to_string())
    } else if adalah_pelanggaran_fk(&error) {
        AppError::Validasi("Kategori tidak ditemukan".to_string())
    } else {
        AppError::Database(error)
    }
}
```

Handler lalu mengubah `Konflik` menjadi error di field `barcode` (satu-satunya
kolom `UNIQUE` di tabel produk), sehingga pesan tampil tepat di bawah isian.

### 5. Pencarian dengan SQL statis

sqlx 0.9 menerima teks SQL berupa `&'static str`. Filter opsional ditulis dengan
pola `($1 IS NULL OR ...)`, sehingga teks SQL tidak pernah dirangkai dari input:

```rust
// src/services/produk.rs
"SELECT p.*, k.nama AS nama_kategori
 FROM produk p
 LEFT JOIN kategori k ON k.id = p.kategori_id
 WHERE ($1::text IS NULL OR p.nama ILIKE $1 OR p.barcode ILIKE $1)
   AND ($2::bigint IS NULL OR p.kategori_id = $2)
   AND (NOT $3 OR p.kategori_id IS NULL)
   AND ($4::boolean IS NULL OR p.aktif = $4)
 ORDER BY p.nama, p.id
 LIMIT $5 OFFSET $6"
```

Kata kunci diubah menjadi pola `%kata%` oleh `pola_ilike`, yang juga meng-escape
`%`, `_`, dan `\` agar dicari apa adanya. Untuk paginasi, query mengambil 51 baris:
baris ke-51 hanya penanda bahwa halaman berikutnya ada (`Halaman::dari_baris`).

### 6. Form produk dan validasi

`ProdukForm` menerima semua field sebagai `String` dengan `#[serde(default)]`,
jadi field yang tidak dikirim (misalnya `stok_awal` di form ubah) menjadi string
kosong, bukan error. `validasi()` memeriksa semua field lalu mencocokkan hasilnya:

```rust
// src/routes/produk.rs
match (nama, barcode, kategori_id, satuan, harga_jual, harga_beli, stok_awal, stok_minimum) {
    (Some(nama), Some(barcode), Some(kategori_id), /* ... */) => Ok((DataProduk { /* ... */ }, stok_awal)),
    _ => Err(error),
}
```

Perhatikan `kategori_id` bertipe `Option<Option<i64>>`: lapisan luar berarti
"isian valid atau tidak", lapisan dalam berarti "ada kategori atau tanpa kategori".

### 7. Pencarian langsung dengan htmx

```html
<!-- templates/produk/daftar.html -->
<input type="search" id="q" name="q" value="{{ filter.q }}" placeholder="Nama atau barcode"
       hx-get="/produk" hx-trigger="input changed delay:300ms, search"
       hx-target="#tabel-produk" hx-swap="innerHTML" hx-push-url="true"
       hx-include="closest form" hx-indicator="#muat-produk">
```

Handler yang sama melayani dua jenis request:

```rust
// src/routes/produk.rs
let mut respons = if adalah_htmx(&headers) {
    render(&TabelProduk { produk: hasil.isi, paginasi, boleh_kelola })?.into_response()
} else {
    render(&HalamanDaftarProduk { /* ... */ })?.into_response()
};
respons.headers_mut().insert(header::VARY, HeaderValue::from_static("HX-Request"));
```

`daftar.html` meng-include `_tabel.html`, dan `TabelProduk` merender file yang
sama, jadi tampilan keduanya tidak pernah berbeda. Header `Vary` mencegah browser
menampilkan partial dari cache saat pengguna membuka URL yang sama secara penuh.

### 8. Seed demo

`scripts/seed_demo.sql` memakai `\set ON_ERROR_STOP on` dan blok `DO $$ ... $$`
untuk berhenti dengan pesan jelas jika belum ada pemilik atau produk sudah ada.
Satu `WITH ... INSERT ... RETURNING` memasukkan produk sekaligus mutasi `stok_awal`.

## Kesalahan umum

- **`expected type, found module`** di makro filter: lihat B1.
- **`mismatched types: expected &mut PgConnection, found &mut Transaction`**:
  di fungsi yang menerima `tx: &mut Transaction`, tulis `&mut **tx`.
- **Tes pencarian "mi" juga menemukan "Air mineral"**: `ILIKE '%mi%'` mencocokkan
  bagian kata mana pun. Pakai kata kunci yang lebih spesifik.
- **`&` di URL tampil sebagai `&#38;` di HTML**: itu benar. Askama meng-escape
  atribut HTML, dan browser mengubahnya kembali menjadi `&` saat membuka tautan.
- **`error returned from database: duplicate key value violates unique constraint`
  tampil sebagai error 500**: pelanggaran belum diterjemahkan. Bungkus query dengan
  `.map_err(terjemahkan_error)`.
- **Clippy `too_many_arguments`** biasanya muncul di fungsi dengan lebih dari 7
  parameter. `ubah_stok` punya tepat 7, sesuai dokumen perancangan.

## Latihan pengembangan

Tambahkan filter "hanya stok menipis" di daftar produk.

Petunjuk:

1. Tambahkan field `hanya_menipis: bool` ke `FilterProduk`, dan kondisi
   `AND (NOT $7 OR p.stok <= p.stok_minimum)` di query `cari` (geser nomor
   parameter `LIMIT`/`OFFSET`).
2. Baca parameter `?menipis=1` di `baca_filter`, tambahkan checkbox di form filter,
   dan sertakan di `Paginasi::baru`.
3. Tes di `tests/produk.rs`:

```rust
#[sqlx::test]
async fn filter_hanya_menipis(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("Gula", 18000);
    data.stok_minimum = 10;
    produk::buat(&db, &data, 3, pemilik).await.unwrap();
    buat_produk(&db, "Beras", 78000, 20, pemilik).await;

    let mut f = filter("");
    f.hanya_menipis = true;
    let hasil = produk::cari(&db, &f, 1).await.unwrap();
    assert_eq!(hasil.isi.len(), 1);
    assert_eq!(hasil.isi[0].nama, "Gula");
}
```

## Titik periksa

```bash
git diff tahap-2 tahap-3 --stat
git diff tahap-2 tahap-3 -- src/services/stok.rs src/services/produk.rs
```
