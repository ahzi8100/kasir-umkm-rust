# B5 — Layar kasir dan transaksi (tag `tahap-5`)

Ini tahap inti aplikasi: kasir mencari atau men-scan barang, mengisi keranjang,
menerima pembayaran, lalu mencetak struk. Di sisi Rust, kita menulis fungsi
terpenting di seluruh proyek: `services::transaksi::bayar`.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-5
cargo run
```

1. Buka **Kasir**. Ketik "air"; hasil muncul tanpa Enter. Klik **+**.
2. Ketik `8990000000011` lalu Enter: produk langsung masuk keranjang.
3. Klik **Uang pas** atau **20.000**; kembalian dihitung ulang.
4. Tekan **F9**: halaman pindah ke struk. Klik **Cetak**.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Transaksi database yang di-rollback saat di-drop | `bayar` | [A4](A04-ownership.md) |
| `checked_add`, `checked_mul`, `checked_sub` | `bayar`, `keranjang::isi`, `hitung_pembayaran` | [A2](A02-variabel-dan-tipe.md) |
| Lifetime pada pinjaman koneksi (`Transaction<'_, Postgres>`) | `stok::ubah_stok` dipanggil dari `bayar` | [A10](A10-lifetime.md) |
| `impl Trait` di posisi argumen | `render(&impl Template)`, `respons_pesan(impl Into<String>)` | [A8](A08-trait-dan-generic.md) |
| Fungsi murni yang mudah dites | `hitung_pembayaran` | [A6](A06-error.md) |
| `zip` dua iterator | item dan subtotalnya di `bayar` | [A7](A07-koleksi-dan-iterator.md) |
| `let ... else` | `cari_barcode_aktif`, handler `tambah` | [A5](A05-struct-dan-enum.md) |
| `tokio::join!` untuk menjalankan dua future bersamaan | tes `dua_kasir_berebut_stok_terakhir` | [A11](A11-async-dan-konkurensi.md) |

## Langkah membangun ulang

### 1. Migrasi `0004_transaksi.sql`

Salin dari bagian 7. Perhatikan constraint yang mengulang aturan bisnis di
database: `cek_total` (`total = subtotal - diskon`), `cek_bayar`
(`kembalian = dibayar - total`), dan `cek_subtotal_item`. Jika ada bug di Rust
yang menghitung salah, database menolak, jadi angka yang salah tidak pernah tersimpan.

`transaksi_item` menyimpan **salinan** `nama_produk`, `harga_satuan`, dan
`harga_beli_satuan`. Jika pemilik menaikkan harga besok, struk dan laporan
kemarin tetap memakai harga lama.

### 2. Fungsi murni untuk menghitung pembayaran

```rust
// src/services/transaksi.rs
pub fn hitung_pembayaran(subtotal: i64, input: &InputBayar) -> Result<Pembayaran, AppError> {
    if input.diskon < 0 {
        return Err(AppError::Validasi("Diskon tidak boleh negatif".to_string()));
    }
    if input.diskon > subtotal {
        return Err(AppError::Validasi(
            "Diskon tidak boleh melebihi subtotal".to_string(),
        ));
    }
    let total = subtotal
        .checked_sub(input.diskon)
        .ok_or_else(|| AppError::Validasi("Total tidak valid".to_string()))?;

    let (dibayar, kembalian) = match input.metode_bayar {
        MetodeBayar::Tunai => {
            let dibayar = input
                .dibayar
                .ok_or_else(|| AppError::Validasi("Isi jumlah uang yang dibayar".to_string()))?;
            if dibayar < total {
                return Err(AppError::Validasi(format!(
                    "Uang dibayar kurang {}",
                    format_rupiah(total - dibayar)
                )));
            }
            (dibayar, dibayar - total)
        }
        // Non-tunai: pelanggan membayar tepat sebesar total.
        MetodeBayar::Qris | MetodeBayar::Transfer | MetodeBayar::Debit => (total, 0),
    };
    // ...
}
```

Fungsi ini tidak menyentuh database, jadi dites dengan unit test biasa. Ia
dipakai di dua tempat: `bayar` (aturan final) dan panel ringkasan (tampilan
langsung). Karena satu sumber, angka di layar tidak mungkin berbeda dari angka
yang tersimpan.

`match` menyebut ketiga metode non-tunai satu per satu, bukan `_`. Jika kelak
ada metode baru, compiler memaksa kita memutuskan cara menghitungnya.

### 3. `bayar`: delapan langkah, satu transaksi database

Kerangkanya:

```rust
// src/services/transaksi.rs (garis besar)
pub async fn bayar(db: &PgPool, kasir_id: i64, input: &InputBayar,
                   sekarang: DateTime<Utc>, zona: Tz) -> Result<i64, AppError> {
    let mut tx = db.begin().await?;
    // 1. ambil dan kunci keranjang + produk
    // 2. validasi
    // 3. hitung
    // 4. nomor transaksi + INSERT transaksi
    // 5-6. INSERT item + ubah_stok
    // 7. kosongkan keranjang
    tx.commit().await?;   // 8.
    Ok(id)
}
```

Setiap `?` di antara `begin` dan `commit` bisa membuat fungsi kembali lebih
awal. Saat itu `tx` keluar dari scope dan di-*drop*; implementasi `Drop` milik
sqlx menjalankan `ROLLBACK`. Kita tidak menulis satu pun kode pembatalan, tetapi
tidak mungkin ada transaksi setengah jadi. Tes `stok_kurang_membatalkan_seluruh_transaksi`
membuktikannya: stok mi tetap 10 walaupun mi diproses sebelum air yang gagal.

Langkah 1 adalah bagian paling halus:

```rust
let daftar = sqlx::query_as::<_, ItemBayar>(
    "SELECT k.produk_id, p.nama, p.harga_jual, p.harga_beli, p.stok, p.aktif, k.jumlah
     FROM keranjang_item k
     JOIN produk p ON p.id = k.produk_id
     WHERE k.pengguna_id = $1
     ORDER BY p.id
     FOR UPDATE",
)
```

- `ORDER BY p.id` membuat semua kasir mengunci produk dalam urutan yang sama.
  Jika kasir A mengunci mi lalu air, sementara kasir B mengunci air lalu mi,
  keduanya bisa saling menunggu selamanya (deadlock).
- `FOR UPDATE` (tanpa `OF p`) ikut mengunci baris keranjang. Ini yang membuat
  klik ganda aman: request kedua menunggu sampai request pertama commit, lalu
  PostgreSQL membaca ulang baris yang dikunci dan mendapati baris keranjang sudah
  dihapus. Hasilnya "Keranjang masih kosong", bukan transaksi kedua.

Langkah 4 mengambil id sebelum `INSERT`, karena nomor transaksi memuat id:

```rust
let id: i64 = sqlx::query_scalar("SELECT nextval('transaksi_id_seq')")
    .fetch_one(&mut *tx)
    .await?;
let nomor = format_nomor(id, waktu::hari_ini(sekarang, zona));
```

`sekarang` dan `zona` adalah parameter. Tes memakai 3 Desember 17.30 UTC dan
memeriksa nomornya bertanggal `20261204`, karena di WIB sudah tanggal 4.

Langkah 5 dan 6 berjalan berdampingan dengan `zip`:

```rust
for (item, nilai) in daftar.iter().zip(subtotal_item) {
    // INSERT transaksi_item ...
    stok::ubah_stok(&mut tx, item.produk_id, -item.jumlah, JenisMutasi::Penjualan,
                    Some(id), kasir_id, &nomor).await?;
}
```

### 4. Lifetime pada `Transaction<'_, Postgres>`

`ubah_stok` menerima `tx: &mut Transaction<'_, Postgres>`. Tanda `'_` adalah
lifetime: transaksi meminjam sebuah koneksi dari pool selama transaksi hidup.
Kita tidak perlu menamai lifetime itu, cukup memberi tahu compiler bahwa ada
pinjaman di dalamnya. Akibatnya, compiler menolak kode yang mencoba memakai `tx`
setelah `commit()` (yang mengambil `tx` by value), karena pinjamannya sudah berakhir.

### 5. Keranjang di database

```rust
// src/services/keranjang.rs
sqlx::query(
    "INSERT INTO keranjang_item (pengguna_id, produk_id, jumlah)
     VALUES ($1, $2, $3)
     ON CONFLICT (pengguna_id, produk_id)
     DO UPDATE SET jumlah = keranjang_item.jumlah + EXCLUDED.jumlah",
)
```

Satu perintah untuk "tambah baru atau jumlahkan". `EXCLUDED` adalah baris yang
gagal disisipkan karena bentrok primary key.

### 6. Layar kasir: htmx tanpa JavaScript buatan sendiri untuk data

Kotak cari punya dua perilaku:

```html
<!-- templates/kasir/layar.html -->
<form id="form-scan" hx-post="/kasir/scan" hx-target="#hasil-cari" hx-swap="innerHTML" role="search">
  <input type="search" id="kotak-cari" name="q" value="{{ q }}"
         placeholder="Cari nama atau scan barcode (F2)" aria-label="Cari nama atau scan barcode"
         autocomplete="off" autofocus
         hx-get="/kasir/cari" hx-trigger="input changed delay:300ms"
         hx-target="#hasil-cari" hx-swap="innerHTML" hx-sync="closest form:drop"
         hx-indicator="#muat-cari">
</form>
```

Mengetik memicu `GET /kasir/cari` setelah jeda 300 ms. Enter mengirim form ke
`POST /kasir/scan`. Scanner barcode mengetik sangat cepat lalu menekan Enter, jadi
Enter datang sebelum jeda selesai. `hx-sync="closest form:drop"` membuang pencarian
yang tertunda jika scan masih berjalan.

Handler scan memutuskan targetnya sendiri lewat header:

```rust
// src/routes/kasir.rs
let header = [
    ("HX-Retarget", "#keranjang"),
    ("HX-Reswap", "outerHTML"),
    ("HX-Trigger", "keranjang-berubah"),
];
Ok((header, html).into_response())
```

`HX-Trigger` memicu event `keranjang-berubah`, yang didengar panel ringkasan:

```html
<!-- templates/kasir/layar.html -->
<div id="ringkasan" aria-live="polite"
     hx-post="/kasir/ringkasan" hx-include="#form-bayar" hx-swap="innerHTML"
     hx-trigger="load, keranjang-berubah from:body, input delay:300ms from:#form-bayar"></div>
```

Server tidak perlu tahu bagian mana saja yang harus diperbarui; cukup
mengumumkan bahwa keranjang berubah.

### 7. Pesan penolakan dengan status 200

htmx tidak menukar isi respons 4xx/5xx. Karena itu penolakan aturan bisnis
dibalas 200 dengan target lain:

```rust
fn respons_pesan(teks: impl Into<String>) -> Result<Response, AppError> {
    let html = render(&PesanKasir { teks: teks.into() })?;
    let header = [("HX-Retarget", "#pesan-kasir"), ("HX-Reswap", "innerHTML")];
    Ok((header, html).into_response())
}
```

`impl Into<String>` membuat fungsi ini menerima `&str` maupun `String`:
`respons_pesan("Produk tidak ditemukan")` dan `respons_pesan(pesan)` sama-sama
valid tanpa `.to_string()` di pemanggil.

`#pesan-kasir` berada di dalam `#keranjang`, jadi pesan lama otomatis hilang
saat keranjang berubah lagi.

### 8. Satu form, tiga tombol

```html
<!-- templates/kasir/_keranjang.html -->
<form class="keranjang-item" hx-post="/kasir/keranjang/{{ b.item.produk_id }}" hx-target="#keranjang" hx-swap="outerHTML">
  <span class="nama">
    {{ b.item.nama }} <small>@ {{ b.item.harga_jual|rupiah }}</small>
    {% if !b.item.aktif %}<span class="badge badge-nonaktif">nonaktif</span>{% endif %}
    {% if b.item.jumlah > b.item.stok %}<span class="badge badge-menipis">stok tersisa {{ b.item.stok }}</span>{% endif %}
  </span>
  <fieldset role="group">
    <button type="submit" class="secondary" name="jumlah" value="{{ b.item.jumlah - 1 }}" aria-label="Kurangi {{ b.item.nama }}">−</button>
    <output>{{ b.item.jumlah }}</output>
    <button type="submit" class="secondary" name="jumlah" value="{{ b.item.jumlah + 1 }}" aria-label="Tambah {{ b.item.nama }}">+</button>
  </fieldset>
  <span class="angka">{{ b.subtotal|rupiah }}</span>
  <button type="submit" class="secondary outline" name="jumlah" value="0" aria-label="Hapus {{ b.item.nama }}">×</button>
</form>
```

Tombol submit yang diklik ikut mengirim `name=value`-nya. Server hanya punya satu
aturan, "ganti jumlah menjadi N", dan 0 berarti hapus.

### 9. Struk

`transaksi/struk.html` tidak memakai `base.html`. CSS-nya terpisah
(`static/struk.css`) dengan `@page { margin: 0 }` dan lebar `58mm` atau `80mm`
sesuai pengaturan, dipilih lewat kelas `lebar-58`/`lebar-80` di `<body>`.

### 10. Tes balapan

```rust
// tests/transaksi.rs
let (a, b) = tokio::join!(
    transaksi::bayar(&db, kasir1, &input, waktu_tes(), Jakarta),
    transaksi::bayar(&db, kasir2, &input, waktu_tes(), Jakarta),
);
let berhasil = [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count();
assert_eq!(berhasil, 1, "a={a:?} b={b:?}");
```

`tokio::join!` menjalankan kedua future bersamaan di satu task. Saat future
pertama menunggu database, future kedua berjalan. Stok roti hanya 1, jadi tepat
satu yang boleh berhasil.

## Kesalahan umum

- **Klik Bayar dua kali membuat dua transaksi**: kunci baris keranjang juga
  (`FOR UPDATE` tanpa `OF p`), bukan hanya baris produk.
- **Pesan "Stok tidak cukup" tidak muncul di layar**: handler membalas 422, dan
  htmx tidak menukar isi respons 4xx. Balas 200 dengan `HX-Retarget`.
- **Kursor hilang saat mengetik uang dibayar**: field itu ikut ditukar. Simpan
  field di `#form-bayar` yang tidak pernah menjadi target swap.
- **``the trait `Borrow<i64>` is not implemented for `&&i64` ``** di template:
  `{% if let Some(k) = kembalian %}` mengikat `k` sebagai referensi. Tulis
  `{{ (*k)|rupiah }}`.
- **Enter di field diskon memuat ulang halaman**: `#form-bayar` terkirim sebagai
  form biasa. `app.js` mencegahnya dengan `preventDefault()` pada event `submit`.
- **Nomor transaksi bertanggal kemarin untuk transaksi tengah malam**: tanggal
  diambil dari UTC. Pakai `waktu::hari_ini(sekarang, zona)`.

## Latihan pengembangan

Izinkan kasir mengetik jumlah langsung di keranjang (misalnya 24 untuk satu dus).

Petunjuk:

1. Ganti `<output>` dengan `<input type="number" name="jumlah_isi" min="0">` dan
   beri form atribut `hx-trigger="change from:find input, submit"`.
2. Di `JumlahForm`, tambahkan field `jumlah_isi: String`. Jika `jumlah` kosong
   (bukan dari tombol), pakai `jumlah_isi`.
3. Tes di `tests/kasir.rs`:

```rust
#[sqlx::test]
async fn jumlah_bisa_diketik_langsung(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Mi instan goreng", 3_500, 50, kasir).await;
    isi_keranjang(&db, kasir, id, 1).await;

    let uri = format!("/kasir/keranjang/{id}");
    kirim(&app, htmx(post_form(&uri, "jumlah_isi=24", Some(&cookie)))).await;
    let isi = kasir_umkm::services::keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.baris[0].item.jumlah, 24);
}
```

## Titik periksa

```bash
git diff tahap-4 tahap-5 --stat
git diff tahap-4 tahap-5 -- src/services/transaksi.rs src/routes/kasir.rs
```
