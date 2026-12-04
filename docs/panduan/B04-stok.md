# B4 — Manajemen stok (tag `tahap-4`)

Di tahap ini stok bisa bertambah lewat barang masuk dan dikoreksi lewat stok
opname. Setiap perubahan tercatat di riwayat mutasi. Semua operasi memakai
`ubah_stok` dari B3, jadi invarian "stok = jumlah seluruh mutasi" tetap terjaga.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-4
cargo run
```

- **Stok → Barang masuk**: cari produk, pilih, isi jumlah (dan harga beli baru
  bila berubah).
- **Stok → Stok opname**: isi hasil hitung fisik dan alasan. Jika sama dengan stok
  sistem, tidak ada yang dicatat.
- **Stok → Riwayat mutasi**: semua perubahan stok, bisa disaring per produk, jenis,
  dan tanggal.
- **Stok → Stok menipis**: produk yang perlu dibeli ulang.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Enum dengan data (`Disesuaikan { selisih, stok_setelah }`) | `HasilPenyesuaian` | [A5](A05-struct-dan-enum.md) |
| `match` pada hasil service, termasuk pola `A \| B` | `catat_penyesuaian` | [A5](A05-struct-dan-enum.md) |
| `Option::and_then`, `map`, `unwrap_or_default` | `riwayat` (membaca filter) | [A5](A05-struct-dan-enum.md) |
| `Default` dan struct update `..Default::default()` | `FilterMutasi` | [A5](A05-struct-dan-enum.md) |
| Tuple sebagai nilai kembali | `rentang_utc -> (DateTime<Utc>, DateTime<Utc>)` | [A3](A03-fungsi-dan-alur.md) |
| Drop menjalankan rollback | `sesuaikan_stok` saat selisih 0 | [A4](A04-ownership.md) |

## Langkah membangun ulang

### 1. Barang masuk: dua perubahan, satu transaksi

```rust
// src/services/stok.rs
let mut tx = db.begin().await?;
if let Some(harga) = harga_beli_baru {
    // Ini hanya mengubah harga beli, bukan stok, jadi boleh di luar ubah_stok.
    sqlx::query("UPDATE produk SET harga_beli = $1, diperbarui_pada = now() WHERE id = $2")
        .bind(harga)
        .bind(produk_id)
        .execute(&mut *tx)
        .await?;
}
let stok_setelah = ubah_stok(&mut tx, produk_id, jumlah, JenisMutasi::Masuk, None, pengguna_id, catatan)
    .await?;
tx.commit().await?;
```

Harga beli dan stok berubah bersama atau tidak sama sekali. Di sini `tx` adalah
milik fungsi (bukan referensi), jadi cukup `&mut *tx` untuk query dan `&mut tx`
untuk `ubah_stok`.

### 2. Stok opname dengan `FOR UPDATE`

Stok opname berbeda dari barang masuk: pengguna mengisi **stok akhir**, bukan
selisihnya. Kita harus membaca stok sistem dulu, lalu menghitung selisih.

```rust
// src/services/stok.rs
let mut tx = db.begin().await?;

let stok_sistem: i32 = sqlx::query_scalar("SELECT stok FROM produk WHERE id = $1 FOR UPDATE")
    .bind(produk_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::TidakDitemukan)?;

let selisih = stok_fisik - stok_sistem;
if selisih == 0 {
    // Tidak ada yang diubah; transaksi di-rollback otomatis saat `tx` di-drop.
    return Ok(HasilPenyesuaian::TidakBerubah);
}

let stok_setelah = ubah_stok(&mut tx, produk_id, selisih, JenisMutasi::Penyesuaian, None, pengguna_id, alasan.trim())
    .await?;
tx.commit().await?;
```

Janji stok opname kepada pemilik: setelah disimpan, stok sistem **sama dengan**
angka yang ia isi. Tanpa `FOR UPDATE`, janji itu bisa dilanggar:

1. Server membaca stok sistem = 10. Pemilik mengisi 8, jadi selisih = −2.
2. Sebelum server sempat mengubah stok, kasir menyelesaikan penjualan 1 barang;
   stok menjadi 9.
3. Server menerapkan −2; stok menjadi 7, bukan 8 seperti yang diisi pemilik.
   Riwayat mutasi pun mencatat selisih −2, padahal dari sudut pandang stok saat
   itu selisihnya −1.

Dengan `FOR UPDATE`, baris produk terkunci sejak langkah 1. Penjualan di langkah 2
menunggu sampai penyesuaian selesai, lalu dikurangkan dari stok 8. Selisih selalu
dihitung dari angka yang sama dengan angka yang diubah.

### 3. Enum sebagai hasil

```rust
// src/services/stok.rs
pub enum HasilPenyesuaian {
    TidakBerubah,
    Disesuaikan { selisih: i32, stok_setelah: i32 },
}
```

Dibanding mengembalikan `Option<i32>` atau `bool`, enum membuat handler tidak
mungkin lupa menangani kasus "tidak berubah":

```rust
// src/routes/stok.rs
match services::stok::sesuaikan_stok(&state.db, produk_id, stok_fisik, &alasan, pemilik.id).await {
    Ok(HasilPenyesuaian::TidakBerubah) => {
        return Ok(Redirect::to("/stok/penyesuaian?pesan=stok-sama").into_response());
    }
    Ok(HasilPenyesuaian::Disesuaikan { .. }) => {
        return Ok(Redirect::to("/stok/penyesuaian?pesan=stok-disesuaikan").into_response());
    }
    Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => {
        vec![ErrorField::baru("stok_fisik", pesan)]
    }
    Err(e) => return Err(e),
}
```

Pola `AppError::Validasi(pesan) | AppError::Konflik(pesan)` menangkap dua varian
sekaligus, asalkan keduanya mengikat variabel dengan nama dan tipe yang sama.

### 4. Tanggal lokal menjadi batas UTC

Pengguna memilih "4 Desember" di input tanggal. Bagi toko di WIB, hari itu dimulai
pukul 00.00 WIB, yaitu 3 Desember 17.00 UTC. Konversinya ada di satu tempat:

```rust
// src/util/waktu.rs
pub fn awal_hari_utc(tanggal: NaiveDate, zona: Tz) -> DateTime<Utc> {
    let tengah_malam = tanggal.and_time(NaiveTime::MIN);
    match zona.from_local_datetime(&tengah_malam).earliest() {
        Some(waktu) => waktu.with_timezone(&Utc),
        None => tengah_malam.and_utc(),
    }
}

pub fn rentang_utc(dari: NaiveDate, sampai: NaiveDate, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
    let besok = sampai + TimeDelta::days(1);
    (awal_hari_utc(dari, zona), awal_hari_utc(besok, zona))
}
```

Batas akhir eksklusif (`< awal hari berikutnya`) lebih aman daripada
`<= 23:59:59`, karena tidak ada celah untuk transaksi pukul 23.59.59,5.

`from_local_datetime` mengembalikan `LocalResult`, bukan `DateTime`, karena di
zona dengan jam musim panas satu jam lokal bisa tidak ada atau muncul dua kali.
`.earliest()` mengubahnya menjadi `Option`, yang kita tangani tanpa `unwrap()`.

### 5. Filter opsional untuk riwayat

```rust
// src/services/stok.rs
"... WHERE ($1::bigint IS NULL OR m.produk_id = $1)
       AND ($2::text IS NULL OR m.jenis = $2)
       AND ($3::timestamptz IS NULL OR m.dibuat_pada >= $3)
       AND ($4::timestamptz IS NULL OR m.dibuat_pada < $4)
     ORDER BY m.dibuat_pada DESC, m.id DESC
     LIMIT $5 OFFSET $6"
```

`FilterMutasi` menurunkan `Default`, jadi tes cukup menulis field yang dipakai:

```rust
let filter = FilterMutasi {
    produk_id: Some(id),
    jenis: Some(JenisMutasi::Masuk),
    ..FilterMutasi::default()
};
```

### 6. Memilih produk tanpa htmx

Halaman barang masuk dan stok opname berbagi `stok/_cari_produk.html`. Template
induk menetapkan variabel sebelum meng-include:

```html
{% let url_halaman = "/stok/masuk" %}
{% include "stok/_cari_produk.html" %}
```

Hasil pencarian berupa tautan `?produk_id=`, yang membuka form untuk produk itu.
Tidak semua interaksi butuh htmx; tautan biasa sudah cukup dan tombol "kembali"
di browser tetap bekerja.

### 7. Tes invarian

```rust
// tests/stok.rs
async fn periksa_invarian(db: &PgPool, produk_id: i64) {
    assert_eq!(
        i64::from(stok_produk(db, produk_id).await),
        total_mutasi(db, produk_id).await,
    );
    // ... dan setiap stok_setelah sama dengan jumlah berjalan mutasi ...
}
```

Tes `invarian_stok_setelah_operasi_campuran` menjalankan stok awal, barang masuk,
opname, penjualan, penjualan yang gagal, dan opname tanpa selisih, lalu memeriksa
invarian. Penjualan yang gagal tidak boleh meninggalkan baris mutasi.

## Kesalahan umum

- **`cannot borrow tx as mutable more than once`**: jangan menyimpan hasil
  `&mut *tx` ke variabel lalu memakai `tx` lagi. Tulis `&mut *tx` langsung di
  setiap pemanggilan `.execute(...)`/`.fetch_...(...)`.
- **Filter tanggal "hari ini" kehilangan transaksi tengah malam**: tanggal
  dibandingkan langsung dengan `dibuat_pada::date` di SQL (yang memakai UTC).
  Selalu konversi dulu lewat `rentang_utc`.
- **`no method named earliest`**: tambahkan `use chrono::TimeZone;` agar
  `from_local_datetime` tersedia untuk `Tz`.
- **Opname tanpa perubahan tetap mencatat mutasi `jumlah = 0`**: database menolak
  (`CHECK (jumlah <> 0)`), dan pengguna melihat error 500. Periksa `selisih == 0`
  sebelum memanggil `ubah_stok`.

## Latihan pengembangan

Tambahkan kolom **Nilai stok** (stok × harga beli) di halaman stok menipis, dan
total nilainya di bawah tabel.

Petunjuk:

1. Tambahkan method `Produk::nilai_stok(&self) -> Option<i64>` yang memakai
   `i64::from(self.stok).checked_mul(self.harga_beli)`.
2. Di template, tampilkan dengan filter `rupiah` (gunakan
   `{% if let Some(n) = p.nilai_stok() %}`).
3. Hitung total di handler dengan `iter().filter_map(...).sum::<i64>()`, lalu
   kirim ke template.
4. Unit test di `src/models/produk.rs`:

```rust
#[test]
fn nilai_stok_dihitung_dengan_harga_beli() {
    let mut p = produk_contoh();
    p.stok = 12;
    p.harga_beli = 2_900;
    assert_eq!(p.nilai_stok(), Some(34_800));
}
```

## Titik periksa

```bash
git diff tahap-3 tahap-4 --stat
git diff tahap-3 tahap-4 -- src/services/stok.rs src/util/waktu.rs
```
