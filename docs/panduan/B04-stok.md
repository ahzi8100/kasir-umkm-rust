# B4 — Manajemen stok (tag `tahap-4`)

Di tahap ini stok bisa bertambah lewat barang masuk dan dikoreksi lewat stok
opname. Setiap perubahan tercatat di riwayat mutasi. Semua operasi memakai
`ubah_stok` dari B3, jadi invarian "stok = jumlah seluruh mutasi" tetap terjaga.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Enum dengan data (`Disesuaikan { selisih, stok_setelah }`) | `HasilPenyesuaian` | [A5](A05-struct-dan-enum.md) |
| `match` pada hasil service, termasuk pola `A \| B` | `catat_penyesuaian` | [A5](A05-struct-dan-enum.md) |
| `Option::and_then`, `map`, `unwrap_or_default` | `riwayat` (membaca filter) | [A5](A05-struct-dan-enum.md) |
| `Default` dan struct update `..Default::default()` | `FilterMutasi` | [A5](A05-struct-dan-enum.md) |
| Tuple sebagai nilai kembali | `rentang_utc -> (DateTime<Utc>, DateTime<Utc>)` | [A3](A03-fungsi-dan-alur.md) |
| Drop menjalankan rollback | `sesuaikan_stok` saat selisih 0 | [A4](A04-ownership.md) |

## Cara 1: mencoba hasil akhirnya dari tag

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

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B3](B03-produk.md). Untuk
mulai dari bab ini saja, ikuti petunjuk "Cara 2" di [B2](B02-login.md) dengan
tag `tahap-3`.

Tahap ini tidak menambah dependency maupun migrasi.

## Langkah 1 — Tanggal lokal menjadi batas UTC

Riwayat mutasi bisa disaring per tanggal. Pengguna memilih "4 Desember" di input
tanggal. Bagi toko di WIB, hari itu dimulai pukul 00.00 WIB, yaitu 3 Desember
pukul 17.00 UTC. Konversi seperti ini mudah salah, jadi kita tulis di satu
tempat saja.

**Ganti isi `src/util/waktu.rs`:**

<!-- beda: src/util/waktu.rs tahap-3..tahap-4 -->
```diff
@@ -2,8 +2,10 @@
 //!
 //! Waktu disimpan di database dalam UTC (`TIMESTAMPTZ`), lalu dikonversi ke
 //! zona waktu toko hanya saat ditampilkan atau dikelompokkan per hari.
+//! Filter rentang tanggal (yang diisi pengguna dalam tanggal lokal toko)
+//! dikonversi menjadi batas UTC di sini, sebelum dikirim ke SQL.
 
-use chrono::{DateTime, Utc};
+use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
 use chrono_tz::Tz;
 
 /// Mengubah waktu UTC ke zona waktu toko, siap dikirim ke template.
@@ -16,16 +18,93 @@ pub fn format_tanggal(waktu: &DateTime<Tz>) -> String {
     waktu.format("%d/%m/%Y %H:%M").to_string()
 }
 
+/// Format tanggal saja, misalnya `04/12/2026`.
+pub fn format_tanggal_saja(tanggal: &NaiveDate) -> String {
+    tanggal.format("%d/%m/%Y").to_string()
+}
+
+/// Tanggal hari ini menurut zona waktu toko.
+pub fn hari_ini(sekarang: DateTime<Utc>, zona: Tz) -> NaiveDate {
+    sekarang.with_timezone(&zona).date_naive()
+}
+
+/// Tanggal pertama bulan yang memuat `tanggal`.
+pub fn awal_bulan(tanggal: NaiveDate) -> NaiveDate {
+    tanggal.with_day(1).unwrap_or(tanggal)
+}
+
+/// Membaca tanggal dari input HTML `type="date"` (`YYYY-MM-DD`).
+pub fn parse_tanggal(teks: &str) -> Option<NaiveDate> {
+    NaiveDate::parse_from_str(teks.trim(), "%Y-%m-%d").ok()
+}
+
+/// Waktu UTC saat hari `tanggal` dimulai (pukul 00.00) di zona waktu toko.
+///
+/// Contoh: 4 Desember 2026 pukul 00.00 WIB sama dengan 3 Desember 17.00 UTC.
+pub fn awal_hari_utc(tanggal: NaiveDate, zona: Tz) -> DateTime<Utc> {
+    let tengah_malam = tanggal.and_time(NaiveTime::MIN);
+    // `from_local_datetime` bisa memberi nol, satu, atau dua hasil karena
+    // pergantian jam musim panas (DST). Indonesia tidak memakai DST, tetapi
+    // kita tetap menangani semua kemungkinan tanpa `unwrap()`.
+    match zona.from_local_datetime(&tengah_malam).earliest() {
+        Some(waktu) => waktu.with_timezone(&Utc),
+        None => tengah_malam.and_utc(),
+    }
+}
+
+/// Batas UTC untuk rentang tanggal lokal `dari`..=`sampai`.
+///
+/// Batas akhir bersifat eksklusif (awal hari setelah `sampai`), sehingga SQL-nya
+/// `dibuat_pada >= awal AND dibuat_pada < akhir`.
+pub fn rentang_utc(dari: NaiveDate, sampai: NaiveDate, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
+    let besok = sampai + TimeDelta::days(1);
+    (awal_hari_utc(dari, zona), awal_hari_utc(besok, zona))
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
-    use chrono::TimeZone;
+    use chrono_tz::Asia::Jakarta;
 
     #[test]
     fn utc_dikonversi_ke_wib_saat_ditampilkan() {
         // 17.30 UTC tanggal 3 sama dengan 00.30 WIB tanggal 4.
         let utc = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
-        let wib = ke_zona_toko(utc, chrono_tz::Asia::Jakarta);
+        let wib = ke_zona_toko(utc, Jakarta);
         assert_eq!(format_tanggal(&wib), "04/12/2026 00:30");
+        assert_eq!(
+            hari_ini(utc, Jakarta),
+            NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
+        );
+    }
+
+    #[test]
+    fn rentang_tanggal_lokal_menjadi_batas_utc() {
+        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
+        let (awal, akhir) = rentang_utc(tanggal, tanggal, Jakarta);
+        assert_eq!(awal, Utc.with_ymd_and_hms(2026, 12, 3, 17, 0, 0).unwrap());
+        assert_eq!(akhir, Utc.with_ymd_and_hms(2026, 12, 4, 17, 0, 0).unwrap());
+
+        let wita = "Asia/Makassar".parse::<Tz>().unwrap();
+        let (awal_wita, _) = rentang_utc(tanggal, tanggal, wita);
+        assert_eq!(
+            awal_wita,
+            Utc.with_ymd_and_hms(2026, 12, 3, 16, 0, 0).unwrap()
+        );
+    }
+
+    #[test]
+    fn parse_tanggal_dari_input_html() {
+        assert_eq!(
+            parse_tanggal("2026-12-04"),
+            NaiveDate::from_ymd_opt(2026, 12, 4)
+        );
+        assert_eq!(parse_tanggal("04/12/2026"), None);
+        assert_eq!(parse_tanggal(""), None);
+        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
+        assert_eq!(
+            awal_bulan(tanggal),
+            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
+        );
     }
 }
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/util/waktu.rs</code> setelah diubah</summary>

<!-- berkas: src/util/waktu.rs dari tahap-4 -->
```rust
//! Konversi dan format waktu.
//!
//! Waktu disimpan di database dalam UTC (`TIMESTAMPTZ`), lalu dikonversi ke
//! zona waktu toko hanya saat ditampilkan atau dikelompokkan per hari.
//! Filter rentang tanggal (yang diisi pengguna dalam tanggal lokal toko)
//! dikonversi menjadi batas UTC di sini, sebelum dikirim ke SQL.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

/// Mengubah waktu UTC ke zona waktu toko, siap dikirim ke template.
pub fn ke_zona_toko(waktu: DateTime<Utc>, zona: Tz) -> DateTime<Tz> {
    waktu.with_timezone(&zona)
}

/// Format tampilan standar aplikasi, misalnya `04/12/2026 08:37`.
pub fn format_tanggal(waktu: &DateTime<Tz>) -> String {
    waktu.format("%d/%m/%Y %H:%M").to_string()
}

/// Format tanggal saja, misalnya `04/12/2026`.
pub fn format_tanggal_saja(tanggal: &NaiveDate) -> String {
    tanggal.format("%d/%m/%Y").to_string()
}

/// Tanggal hari ini menurut zona waktu toko.
pub fn hari_ini(sekarang: DateTime<Utc>, zona: Tz) -> NaiveDate {
    sekarang.with_timezone(&zona).date_naive()
}

/// Tanggal pertama bulan yang memuat `tanggal`.
pub fn awal_bulan(tanggal: NaiveDate) -> NaiveDate {
    tanggal.with_day(1).unwrap_or(tanggal)
}

/// Membaca tanggal dari input HTML `type="date"` (`YYYY-MM-DD`).
pub fn parse_tanggal(teks: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(teks.trim(), "%Y-%m-%d").ok()
}

/// Waktu UTC saat hari `tanggal` dimulai (pukul 00.00) di zona waktu toko.
///
/// Contoh: 4 Desember 2026 pukul 00.00 WIB sama dengan 3 Desember 17.00 UTC.
pub fn awal_hari_utc(tanggal: NaiveDate, zona: Tz) -> DateTime<Utc> {
    let tengah_malam = tanggal.and_time(NaiveTime::MIN);
    // `from_local_datetime` bisa memberi nol, satu, atau dua hasil karena
    // pergantian jam musim panas (DST). Indonesia tidak memakai DST, tetapi
    // kita tetap menangani semua kemungkinan tanpa `unwrap()`.
    match zona.from_local_datetime(&tengah_malam).earliest() {
        Some(waktu) => waktu.with_timezone(&Utc),
        None => tengah_malam.and_utc(),
    }
}

/// Batas UTC untuk rentang tanggal lokal `dari`..=`sampai`.
///
/// Batas akhir bersifat eksklusif (awal hari setelah `sampai`), sehingga SQL-nya
/// `dibuat_pada >= awal AND dibuat_pada < akhir`.
pub fn rentang_utc(dari: NaiveDate, sampai: NaiveDate, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
    let besok = sampai + TimeDelta::days(1);
    (awal_hari_utc(dari, zona), awal_hari_utc(besok, zona))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Asia::Jakarta;

    #[test]
    fn utc_dikonversi_ke_wib_saat_ditampilkan() {
        // 17.30 UTC tanggal 3 sama dengan 00.30 WIB tanggal 4.
        let utc = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
        let wib = ke_zona_toko(utc, Jakarta);
        assert_eq!(format_tanggal(&wib), "04/12/2026 00:30");
        assert_eq!(
            hari_ini(utc, Jakarta),
            NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
        );
    }

    #[test]
    fn rentang_tanggal_lokal_menjadi_batas_utc() {
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let (awal, akhir) = rentang_utc(tanggal, tanggal, Jakarta);
        assert_eq!(awal, Utc.with_ymd_and_hms(2026, 12, 3, 17, 0, 0).unwrap());
        assert_eq!(akhir, Utc.with_ymd_and_hms(2026, 12, 4, 17, 0, 0).unwrap());

        let wita = "Asia/Makassar".parse::<Tz>().unwrap();
        let (awal_wita, _) = rentang_utc(tanggal, tanggal, wita);
        assert_eq!(
            awal_wita,
            Utc.with_ymd_and_hms(2026, 12, 3, 16, 0, 0).unwrap()
        );
    }

    #[test]
    fn parse_tanggal_dari_input_html() {
        assert_eq!(
            parse_tanggal("2026-12-04"),
            NaiveDate::from_ymd_opt(2026, 12, 4)
        );
        assert_eq!(parse_tanggal("04/12/2026"), None);
        assert_eq!(parse_tanggal(""), None);
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        assert_eq!(
            awal_bulan(tanggal),
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
        );
    }
}
```
<!-- /berkas -->

</details>

- `awal_hari_utc` mengubah tengah malam waktu toko menjadi waktu UTC.
- `rentang_utc` mengembalikan **tuple** berisi dua waktu: awal hari pertama dan
  awal hari **setelah** hari terakhir. Batas akhir yang eksklusif
  (`< awal hari berikutnya`) lebih aman daripada `<= 23:59:59`, karena tidak ada
  celah untuk transaksi pukul 23.59.59,5.
- `from_local_datetime` mengembalikan `LocalResult`, bukan `DateTime`, karena di
  zona dengan jam musim panas satu jam lokal bisa tidak ada atau muncul dua
  kali. `.earliest()` mengubahnya menjadi `Option`, yang ditangani tanpa
  `unwrap()`.
- `hari_ini` menerima `sekarang` sebagai parameter, seperti fungsi lain yang
  butuh waktu saat ini.
- `parse_tanggal` membaca isian `<input type="date">` (bentuknya
  `2026-12-04`) dan mengembalikan `None` jika tidak sah. `format_tanggal_saja`
  dan `awal_bulan` dipakai untuk tampilan dan nilai bawaan filter.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `29 passed`: dua tes waktu baru.

## Langkah 2 — Barang masuk, stok opname, riwayat, dan stok menipis di service

**Ganti isi `src/services/stok.rs`.** Fungsi `ubah_stok` dari Tahap 3 tidak
berubah; yang baru adalah empat fungsi di bawahnya:

<!-- beda: src/services/stok.rs tahap-3..tahap-4 -->
```diff
@@ -5,10 +5,13 @@
 //! setiap perubahan stok bisa ditelusuri dan berlaku invarian:
 //! `produk.stok` = jumlah seluruh `mutasi_stok.jumlah` milik produk itu.
 
-use sqlx::{Postgres, Transaction};
+use chrono::{DateTime, Utc};
+use sqlx::{PgPool, Postgres, Transaction};
 
 use crate::error::AppError;
-use crate::models::stok::JenisMutasi;
+use crate::models::produk::Produk;
+use crate::models::stok::{JenisMutasi, MutasiStok};
+use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};
 
 /// Menambah (`jumlah` positif) atau mengurangi (`jumlah` negatif) stok produk,
 /// lalu mencatat mutasinya. Mengembalikan stok setelah perubahan.
@@ -78,3 +81,162 @@ pub async fn ubah_stok(
 
     Ok(stok_setelah)
 }
+
+// ---------------------------------------------------------------------------
+// Barang masuk, penyesuaian, riwayat, dan stok menipis
+// ---------------------------------------------------------------------------
+
+/// Mencatat barang masuk. Jika `harga_beli_baru` diisi, harga beli produk ikut
+/// diperbarui (misalnya karena harga dari supplier naik).
+pub async fn barang_masuk(
+    db: &PgPool,
+    produk_id: i64,
+    jumlah: i32,
+    harga_beli_baru: Option<i64>,
+    catatan: &str,
+    pengguna_id: i64,
+) -> Result<i32, AppError> {
+    if jumlah <= 0 {
+        return Err(AppError::Validasi(
+            "Jumlah barang masuk harus lebih dari 0".to_string(),
+        ));
+    }
+
+    let mut tx = db.begin().await?;
+    if let Some(harga) = harga_beli_baru {
+        // Ini hanya mengubah harga beli, bukan stok, jadi boleh di luar ubah_stok.
+        sqlx::query("UPDATE produk SET harga_beli = $1, diperbarui_pada = now() WHERE id = $2")
+            .bind(harga)
+            .bind(produk_id)
+            .execute(&mut *tx)
+            .await?;
+    }
+    let stok_setelah = ubah_stok(
+        &mut tx,
+        produk_id,
+        jumlah,
+        JenisMutasi::Masuk,
+        None,
+        pengguna_id,
+        catatan,
+    )
+    .await?;
+    tx.commit().await?;
+    Ok(stok_setelah)
+}
+
+/// Hasil stok opname.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum HasilPenyesuaian {
+    /// Stok fisik sama dengan stok sistem; tidak ada mutasi yang dicatat.
+    TidakBerubah,
+    /// Stok diubah sebesar selisih (positif atau negatif).
+    Disesuaikan { selisih: i32, stok_setelah: i32 },
+}
+
+/// Stok opname: menyamakan stok sistem dengan hasil hitung fisik.
+pub async fn sesuaikan_stok(
+    db: &PgPool,
+    produk_id: i64,
+    stok_fisik: i32,
+    alasan: &str,
+    pengguna_id: i64,
+) -> Result<HasilPenyesuaian, AppError> {
+    if stok_fisik < 0 {
+        return Err(AppError::Validasi(
+            "Stok fisik tidak boleh negatif".to_string(),
+        ));
+    }
+    if alasan.trim().is_empty() {
+        return Err(AppError::Validasi(
+            "Alasan penyesuaian wajib diisi".to_string(),
+        ));
+    }
+
+    let mut tx = db.begin().await?;
+
+    // `FOR UPDATE` mengunci baris produk sampai transaksi selesai. Tanpa kunci,
+    // penjualan yang terjadi di antara SELECT dan UPDATE akan membuat selisih
+    // yang kita hitung menjadi salah.
+    let stok_sistem: i32 = sqlx::query_scalar("SELECT stok FROM produk WHERE id = $1 FOR UPDATE")
+        .bind(produk_id)
+        .fetch_optional(&mut *tx)
+        .await?
+        .ok_or(AppError::TidakDitemukan)?;
+
+    let selisih = stok_fisik - stok_sistem;
+    if selisih == 0 {
+        // Tidak ada yang diubah; transaksi di-rollback otomatis saat `tx` di-drop.
+        return Ok(HasilPenyesuaian::TidakBerubah);
+    }
+
+    let stok_setelah = ubah_stok(
+        &mut tx,
+        produk_id,
+        selisih,
+        JenisMutasi::Penyesuaian,
+        None,
+        pengguna_id,
+        alasan.trim(),
+    )
+    .await?;
+    tx.commit().await?;
+    Ok(HasilPenyesuaian::Disesuaikan {
+        selisih,
+        stok_setelah,
+    })
+}
+
+/// Kriteria riwayat mutasi. Batas waktu dalam UTC; `sampai` eksklusif.
+#[derive(Debug, Clone, Default)]
+pub struct FilterMutasi {
+    pub produk_id: Option<i64>,
+    pub jenis: Option<JenisMutasi>,
+    pub dari: Option<DateTime<Utc>>,
+    pub sampai: Option<DateTime<Utc>>,
+}
+
+/// Riwayat mutasi terbaru lebih dulu, 50 baris per halaman.
+pub async fn riwayat_mutasi(
+    db: &PgPool,
+    filter: &FilterMutasi,
+    hal: i64,
+) -> Result<Halaman<MutasiStok>, AppError> {
+    let baris = sqlx::query_as::<_, MutasiStok>(
+        "SELECT m.id, m.produk_id, p.nama AS nama_produk, m.jenis, m.jumlah, m.stok_setelah,
+                m.transaksi_id, u.nama AS nama_pengguna, m.catatan, m.dibuat_pada
+         FROM mutasi_stok m
+         JOIN produk p ON p.id = m.produk_id
+         JOIN pengguna u ON u.id = m.pengguna_id
+         WHERE ($1::bigint IS NULL OR m.produk_id = $1)
+           AND ($2::text IS NULL OR m.jenis = $2)
+           AND ($3::timestamptz IS NULL OR m.dibuat_pada >= $3)
+           AND ($4::timestamptz IS NULL OR m.dibuat_pada < $4)
+         ORDER BY m.dibuat_pada DESC, m.id DESC
+         LIMIT $5 OFFSET $6",
+    )
+    .bind(filter.produk_id)
+    .bind(filter.jenis.map(|j| j.as_str()))
+    .bind(filter.dari)
+    .bind(filter.sampai)
+    .bind(BARIS_PER_HALAMAN + 1)
+    .bind(offset_halaman(hal))
+    .fetch_all(db)
+    .await?;
+    Ok(Halaman::dari_baris(baris, hal))
+}
+
+/// Produk aktif yang stoknya sama dengan atau di bawah stok minimum,
+/// yang paling kekurangan lebih dulu.
+pub async fn produk_menipis(db: &PgPool) -> Result<Vec<Produk>, AppError> {
+    let daftar = sqlx::query_as::<_, Produk>(
+        "SELECT p.*, k.nama AS nama_kategori
+         FROM produk p
+         LEFT JOIN kategori k ON k.id = p.kategori_id
+         WHERE p.aktif AND p.stok <= p.stok_minimum
+         ORDER BY (p.stok_minimum - p.stok) DESC, p.nama",
+    )
+    .fetch_all(db)
+    .await?;
+    Ok(daftar)
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/stok.rs</code> setelah diubah</summary>

<!-- berkas: src/services/stok.rs dari tahap-4 -->
```rust
//! Satu-satunya pintu untuk mengubah stok produk (aturan 8.1).
//!
//! Kolom `produk.stok` hanya boleh diubah lewat [`ubah_stok`]. Fungsi ini selalu
//! menulis satu baris `mutasi_stok` di transaksi database yang sama, sehingga
//! setiap perubahan stok bisa ditelusuri dan berlaku invarian:
//! `produk.stok` = jumlah seluruh `mutasi_stok.jumlah` milik produk itu.

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};

use crate::error::AppError;
use crate::models::produk::Produk;
use crate::models::stok::{JenisMutasi, MutasiStok};
use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};

/// Menambah (`jumlah` positif) atau mengurangi (`jumlah` negatif) stok produk,
/// lalu mencatat mutasinya. Mengembalikan stok setelah perubahan.
///
/// Parameter `tx` bertipe `&mut Transaction`, bukan pool. Dengan begitu
/// compiler memaksa pemanggil menjalankannya di dalam transaksi database:
/// jika langkah lain dalam transaksi itu gagal, perubahan stok ikut dibatalkan.
/// `'_` adalah *lifetime*: transaksi ini meminjam koneksi dari pool, dan
/// pinjaman itu harus tetap hidup selama `tx` dipakai.
pub async fn ubah_stok(
    tx: &mut Transaction<'_, Postgres>,
    produk_id: i64,
    jumlah: i32,
    jenis: JenisMutasi,
    transaksi_id: Option<i64>,
    pengguna_id: i64,
    catatan: &str,
) -> Result<i32, AppError> {
    if jumlah == 0 {
        return Err(AppError::Validasi(
            "Jumlah perubahan stok tidak boleh 0".to_string(),
        ));
    }

    // Update bersyarat: baris hanya berubah jika stok tidak menjadi negatif.
    // Pemeriksaan dan perubahan terjadi dalam satu perintah SQL, jadi aman
    // walaupun dua kasir menjual produk yang sama pada saat bersamaan.
    //
    // `&mut **tx`: `tx` adalah `&mut Transaction`; `*tx` adalah `Transaction`;
    // `**tx` adalah koneksi di dalamnya (lewat `Deref`). sqlx butuh `&mut` koneksi.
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

    let Some(stok_setelah) = stok_setelah else {
        // Tidak ada baris yang berubah: produknya tidak ada, atau stoknya kurang.
        let nama: Option<String> = sqlx::query_scalar("SELECT nama FROM produk WHERE id = $1")
            .bind(produk_id)
            .fetch_optional(&mut **tx)
            .await?;
        return match nama {
            Some(nama) => Err(AppError::Konflik(format!("Stok {nama} tidak cukup"))),
            None => Err(AppError::TidakDitemukan),
        };
    };

    sqlx::query(
        "INSERT INTO mutasi_stok (produk_id, jenis, jumlah, stok_setelah, transaksi_id, pengguna_id, catatan)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(produk_id)
    .bind(jenis.as_str())
    .bind(jumlah)
    .bind(stok_setelah)
    .bind(transaksi_id)
    .bind(pengguna_id)
    .bind(catatan)
    .execute(&mut **tx)
    .await?;

    Ok(stok_setelah)
}

// ---------------------------------------------------------------------------
// Barang masuk, penyesuaian, riwayat, dan stok menipis
// ---------------------------------------------------------------------------

/// Mencatat barang masuk. Jika `harga_beli_baru` diisi, harga beli produk ikut
/// diperbarui (misalnya karena harga dari supplier naik).
pub async fn barang_masuk(
    db: &PgPool,
    produk_id: i64,
    jumlah: i32,
    harga_beli_baru: Option<i64>,
    catatan: &str,
    pengguna_id: i64,
) -> Result<i32, AppError> {
    if jumlah <= 0 {
        return Err(AppError::Validasi(
            "Jumlah barang masuk harus lebih dari 0".to_string(),
        ));
    }

    let mut tx = db.begin().await?;
    if let Some(harga) = harga_beli_baru {
        // Ini hanya mengubah harga beli, bukan stok, jadi boleh di luar ubah_stok.
        sqlx::query("UPDATE produk SET harga_beli = $1, diperbarui_pada = now() WHERE id = $2")
            .bind(harga)
            .bind(produk_id)
            .execute(&mut *tx)
            .await?;
    }
    let stok_setelah = ubah_stok(
        &mut tx,
        produk_id,
        jumlah,
        JenisMutasi::Masuk,
        None,
        pengguna_id,
        catatan,
    )
    .await?;
    tx.commit().await?;
    Ok(stok_setelah)
}

/// Hasil stok opname.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HasilPenyesuaian {
    /// Stok fisik sama dengan stok sistem; tidak ada mutasi yang dicatat.
    TidakBerubah,
    /// Stok diubah sebesar selisih (positif atau negatif).
    Disesuaikan { selisih: i32, stok_setelah: i32 },
}

/// Stok opname: menyamakan stok sistem dengan hasil hitung fisik.
pub async fn sesuaikan_stok(
    db: &PgPool,
    produk_id: i64,
    stok_fisik: i32,
    alasan: &str,
    pengguna_id: i64,
) -> Result<HasilPenyesuaian, AppError> {
    if stok_fisik < 0 {
        return Err(AppError::Validasi(
            "Stok fisik tidak boleh negatif".to_string(),
        ));
    }
    if alasan.trim().is_empty() {
        return Err(AppError::Validasi(
            "Alasan penyesuaian wajib diisi".to_string(),
        ));
    }

    let mut tx = db.begin().await?;

    // `FOR UPDATE` mengunci baris produk sampai transaksi selesai. Tanpa kunci,
    // penjualan yang terjadi di antara SELECT dan UPDATE akan membuat selisih
    // yang kita hitung menjadi salah.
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

    let stok_setelah = ubah_stok(
        &mut tx,
        produk_id,
        selisih,
        JenisMutasi::Penyesuaian,
        None,
        pengguna_id,
        alasan.trim(),
    )
    .await?;
    tx.commit().await?;
    Ok(HasilPenyesuaian::Disesuaikan {
        selisih,
        stok_setelah,
    })
}

/// Kriteria riwayat mutasi. Batas waktu dalam UTC; `sampai` eksklusif.
#[derive(Debug, Clone, Default)]
pub struct FilterMutasi {
    pub produk_id: Option<i64>,
    pub jenis: Option<JenisMutasi>,
    pub dari: Option<DateTime<Utc>>,
    pub sampai: Option<DateTime<Utc>>,
}

/// Riwayat mutasi terbaru lebih dulu, 50 baris per halaman.
pub async fn riwayat_mutasi(
    db: &PgPool,
    filter: &FilterMutasi,
    hal: i64,
) -> Result<Halaman<MutasiStok>, AppError> {
    let baris = sqlx::query_as::<_, MutasiStok>(
        "SELECT m.id, m.produk_id, p.nama AS nama_produk, m.jenis, m.jumlah, m.stok_setelah,
                m.transaksi_id, u.nama AS nama_pengguna, m.catatan, m.dibuat_pada
         FROM mutasi_stok m
         JOIN produk p ON p.id = m.produk_id
         JOIN pengguna u ON u.id = m.pengguna_id
         WHERE ($1::bigint IS NULL OR m.produk_id = $1)
           AND ($2::text IS NULL OR m.jenis = $2)
           AND ($3::timestamptz IS NULL OR m.dibuat_pada >= $3)
           AND ($4::timestamptz IS NULL OR m.dibuat_pada < $4)
         ORDER BY m.dibuat_pada DESC, m.id DESC
         LIMIT $5 OFFSET $6",
    )
    .bind(filter.produk_id)
    .bind(filter.jenis.map(|j| j.as_str()))
    .bind(filter.dari)
    .bind(filter.sampai)
    .bind(BARIS_PER_HALAMAN + 1)
    .bind(offset_halaman(hal))
    .fetch_all(db)
    .await?;
    Ok(Halaman::dari_baris(baris, hal))
}

/// Produk aktif yang stoknya sama dengan atau di bawah stok minimum,
/// yang paling kekurangan lebih dulu.
pub async fn produk_menipis(db: &PgPool) -> Result<Vec<Produk>, AppError> {
    let daftar = sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE p.aktif AND p.stok <= p.stok_minimum
         ORDER BY (p.stok_minimum - p.stok) DESC, p.nama",
    )
    .fetch_all(db)
    .await?;
    Ok(daftar)
}
```
<!-- /berkas -->

</details>

**Barang masuk: dua perubahan, satu transaksi.** `barang_masuk` bisa mengubah
harga beli dan menambah stok. Keduanya terjadi dalam satu transaksi, jadi berubah
bersama atau tidak sama sekali. Di sini `tx` adalah milik fungsi (bukan
referensi), jadi cukup `&mut *tx` untuk query dan `&mut tx` untuk `ubah_stok`.

**Stok opname dengan `FOR UPDATE`.** Stok opname berbeda dari barang masuk:
pengguna mengisi **stok akhir**, bukan selisihnya. Server harus membaca stok
sistem dulu, lalu menghitung selisihnya. Janji stok opname kepada pemilik:
setelah disimpan, stok sistem **sama dengan** angka yang ia isi. Tanpa
`FOR UPDATE`, janji itu bisa dilanggar:

1. Server membaca stok sistem = 10. Pemilik mengisi 8, jadi selisih = −2.
2. Sebelum server sempat mengubah stok, kasir menyelesaikan penjualan 1 barang;
   stok menjadi 9.
3. Server menerapkan −2; stok menjadi 7, bukan 8 seperti yang diisi pemilik.

Dengan `SELECT ... FOR UPDATE`, baris produk terkunci sejak langkah 1. Penjualan
di langkah 2 menunggu sampai penyesuaian selesai, lalu dikurangkan dari stok 8.

**Enum sebagai hasil.** `sesuaikan_stok` mengembalikan `HasilPenyesuaian`:

```rust
// src/services/stok.rs
pub enum HasilPenyesuaian {
    TidakBerubah,
    Disesuaikan { selisih: i32, stok_setelah: i32 },
}
```

Dibanding `Option<i32>` atau `bool`, enum membuat handler tidak mungkin lupa
menangani kasus "tidak berubah". Jika selisihnya 0, fungsi kembali tanpa
`commit()`, dan transaksi di-rollback otomatis saat `tx` di-*drop*.

**Filter opsional untuk riwayat.** `riwayat_mutasi` memakai pola
`($1 IS NULL OR ...)` yang sama dengan pencarian produk. `FilterMutasi`
menurunkan `Default`, jadi tes cukup menulis field yang dipakai:

```rust
let filter = FilterMutasi {
    produk_id: Some(id),
    jenis: Some(JenisMutasi::Masuk),
    ..FilterMutasi::default()
};
```

`..FilterMutasi::default()` (*struct update syntax*) mengisi field sisanya dengan
nilai bawaan.

**Ganti isi `src/models/produk.rs`:** tambahkan method `kekurangan` untuk halaman
stok menipis.

<!-- beda: src/models/produk.rs tahap-3..tahap-4 -->
```diff
@@ -35,6 +35,11 @@ impl Produk {
         self.stok <= self.stok_minimum
     }
 
+    /// Selisih stok terhadap stok minimum (0 jika stok sudah cukup).
+    pub fn kekurangan(&self) -> i32 {
+        (self.stok_minimum - self.stok).max(0)
+    }
+
     /// Nama kategori untuk ditampilkan.
     pub fn label_kategori(&self) -> &str {
         self.nama_kategori.as_deref().unwrap_or("Tanpa kategori")
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/models/produk.rs</code> setelah diubah</summary>

<!-- berkas: src/models/produk.rs dari tahap-4 -->
```rust
//! Data kategori dan produk.

use chrono::{DateTime, Utc};

/// Kategori produk beserta jumlah produk di dalamnya.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Kategori {
    pub id: i64,
    pub nama: String,
    pub jumlah_produk: i64,
}

/// Produk di katalog, lengkap dengan nama kategorinya (hasil `LEFT JOIN`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Produk {
    pub id: i64,
    pub kategori_id: Option<i64>,
    /// `None` jika produk tidak punya kategori.
    pub nama_kategori: Option<String>,
    pub barcode: Option<String>,
    pub nama: String,
    pub satuan: String,
    pub harga_jual: i64,
    pub harga_beli: i64,
    pub stok: i32,
    pub stok_minimum: i32,
    pub aktif: bool,
    pub dibuat_pada: DateTime<Utc>,
    pub diperbarui_pada: DateTime<Utc>,
}

impl Produk {
    /// Stok sama dengan atau di bawah stok minimum.
    pub fn menipis(&self) -> bool {
        self.stok <= self.stok_minimum
    }

    /// Selisih stok terhadap stok minimum (0 jika stok sudah cukup).
    pub fn kekurangan(&self) -> i32 {
        (self.stok_minimum - self.stok).max(0)
    }

    /// Nama kategori untuk ditampilkan.
    pub fn label_kategori(&self) -> &str {
        self.nama_kategori.as_deref().unwrap_or("Tanpa kategori")
    }
}
```
<!-- /berkas -->

</details>

`(self.stok_minimum - self.stok).max(0)`: jika stok sudah cukup, hasil
pengurangannya negatif, dan `max(0)` mengubahnya menjadi 0.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya tetap `29 passed`; fungsi-fungsi baru ini diuji lewat tes integrasi di
Langkah 5.

## Langkah 3 — Halaman stok

**Buat `templates/stok/_cari_produk.html`**, potongan pencarian yang dipakai
halaman barang masuk dan stok opname:

<!-- berkas: templates/stok/_cari_produk.html dari tahap-4 -->
```html
{#- Pencarian produk bersama untuk halaman barang masuk dan stok opname.
    Membutuhkan variabel: url_halaman, q, hasil. -#}
<form method="get" action="{{ url_halaman }}" role="search" class="form-sedang">
  <fieldset role="group">
    <input type="search" name="q" value="{{ q }}" placeholder="Cari nama atau barcode produk" aria-label="Cari produk" autofocus>
    <button type="submit">Cari</button>
  </fieldset>
</form>
{% if !q.is_empty() %}
  {% if hasil.is_empty() %}
  <p>Tidak ada produk yang cocok dengan "{{ q }}".</p>
  {% else %}
  <div class="overflow-auto">
  <table class="rapat">
    <thead><tr><th>Produk</th><th class="angka">Stok</th><th></th></tr></thead>
    <tbody>
      {% for p in hasil %}
      <tr>
        <td>
          {{ p.nama }}
          {% if !p.aktif %}<span class="badge badge-nonaktif">nonaktif</span>{% endif %}
          {% if let Some(barcode) = p.barcode %}<br><small>{{ barcode }}</small>{% endif %}
        </td>
        <td class="angka">{{ p.stok }} {{ p.satuan }}</td>
        <td><a href="{{ url_halaman }}?produk_id={{ p.id }}" role="button" class="outline">Pilih</a></td>
      </tr>
      {% endfor %}
    </tbody>
  </table>
  </div>
  {% endif %}
{% endif %}
```
<!-- /berkas -->

Hasil pencarian berupa tautan `?produk_id=`, yang membuka form untuk produk itu.
Tidak semua interaksi butuh htmx; tautan biasa sudah cukup, dan tombol Back di
browser tetap bekerja.

**Buat `templates/stok/masuk.html`** dan **`templates/stok/penyesuaian.html`:**

<!-- berkas: templates/stok/masuk.html dari tahap-4 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<hgroup>
  <h1>Barang masuk</h1>
  <p>Catat barang yang datang dari supplier. <a href="/stok/menipis">Lihat stok menipis</a></p>
</hgroup>
{% if let Some(p) = produk %}
<article class="form-sedang">
  <header>
    <strong>{{ p.nama }}</strong><br>
    <small>Stok sekarang: {{ p.stok }} {{ p.satuan }} · Harga beli saat ini: {{ p.harga_beli|rupiah }}</small>
  </header>
  <form method="post" action="/stok/masuk">
    <input type="hidden" name="produk_id" value="{{ p.id }}">
    {% call m::field("Jumlah masuk", "jumlah", form.jumlah, error.untuk("jumlah")) %}{% endcall %}
    {% call m::field("Harga beli baru per satuan (opsional)", "harga_beli", form.harga_beli, error.untuk("harga_beli")) %}{% endcall %}
    {% call m::field("Catatan (opsional, misalnya nama supplier)", "catatan", form.catatan, error.untuk("catatan")) %}{% endcall %}
    <div class="grid">
      <a href="/stok/masuk" role="button" class="secondary outline">Pilih produk lain</a>
      <button type="submit">Simpan barang masuk</button>
    </div>
  </form>
</article>
{% else %}
{% let url_halaman = "/stok/masuk" %}
{% include "stok/_cari_produk.html" %}
{% endif %}
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: templates/stok/penyesuaian.html dari tahap-4 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<hgroup>
  <h1>Stok opname</h1>
  <p>Samakan stok di sistem dengan hasil hitung fisik di rak.</p>
</hgroup>
{% if let Some(p) = produk %}
<article class="form-sedang">
  <header>
    <strong>{{ p.nama }}</strong><br>
    <small>Stok di sistem: {{ p.stok }} {{ p.satuan }}</small>
  </header>
  <form method="post" action="/stok/penyesuaian">
    <input type="hidden" name="produk_id" value="{{ p.id }}">
    {% call m::field("Stok fisik (hasil hitung)", "stok_fisik", form.stok_fisik, error.untuk("stok_fisik")) %}{% endcall %}
    {% call m::field("Alasan (wajib, misalnya rusak, hilang, salah hitung)", "alasan", form.alasan, error.untuk("alasan")) %}{% endcall %}
    <div class="grid">
      <a href="/stok/penyesuaian" role="button" class="secondary outline">Pilih produk lain</a>
      <button type="submit">Simpan penyesuaian</button>
    </div>
  </form>
</article>
{% else %}
{% let url_halaman = "/stok/penyesuaian" %}
{% include "stok/_cari_produk.html" %}
{% endif %}
{% endblock %}
```
<!-- /berkas -->

Kedua template menetapkan variabel sebelum meng-include potongan pencarian:

```html
{% let url_halaman = "/stok/masuk" %}
{% include "stok/_cari_produk.html" %}
```

Template yang di-include bisa memakai variabel `url_halaman`, sehingga satu
potongan bisa mengarah ke dua halaman berbeda.

**Buat `templates/stok/mutasi.html`** dan **`templates/stok/menipis.html`:**

<!-- berkas: templates/stok/mutasi.html dari tahap-4 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Riwayat mutasi stok</h1>
  <p>Setiap perubahan stok tercatat di sini, terbaru lebih dulu.</p>
</hgroup>
<form method="get" action="/stok/mutasi" class="filter">
  {% if let Some(p) = produk %}
  <div>
    <input type="hidden" name="produk" value="{{ p.id }}">
    <label>Produk</label>
    <p><strong>{{ p.nama }}</strong> · <a href="/stok/mutasi">semua produk</a></p>
  </div>
  {% endif %}
  <div>
    <label for="jenis">Jenis</label>
    <select id="jenis" name="jenis">
      <option value="">Semua jenis</option>
      {% for j in pilihan_jenis %}
      <option value="{{ j.as_str() }}" {% if jenis == j.as_str() %}selected{% endif %}>{{ j }}</option>
      {% endfor %}
    </select>
  </div>
  <div>
    <label for="dari">Dari tanggal</label>
    <input type="date" id="dari" name="dari" value="{{ dari }}">
  </div>
  <div>
    <label for="sampai">Sampai tanggal</label>
    <input type="date" id="sampai" name="sampai" value="{{ sampai }}">
  </div>
  <div><button type="submit" class="secondary">Terapkan</button></div>
</form>
{% if mutasi.is_empty() %}
<p>Belum ada mutasi yang cocok.</p>
{% else %}
<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr>
      <th>Waktu</th><th>Produk</th><th>Jenis</th><th class="angka">Jumlah</th>
      <th class="angka">Stok setelah</th><th>Pengguna</th><th>Catatan</th>
    </tr>
  </thead>
  <tbody>
    {% for baris in mutasi %}
    <tr>
      <td>{{ baris.waktu|tanggal }}</td>
      <td><a href="/stok/mutasi?produk={{ baris.m.produk_id }}">{{ baris.m.nama_produk }}</a></td>
      <td>
        {{ baris.m.jenis }}
        {% if let Some(transaksi_id) = baris.m.transaksi_id %}<br><small>transaksi #{{ transaksi_id }}</small>{% endif %}
      </td>
      <td class="angka">{% if baris.m.jumlah > 0 %}+{% endif %}{{ baris.m.jumlah }}</td>
      <td class="angka">{{ baris.m.stok_setelah }}</td>
      <td>{{ baris.m.nama_pengguna }}</td>
      <td>{{ baris.m.catatan }}</td>
    </tr>
    {% endfor %}
  </tbody>
</table>
</div>
{% endif %}
{% include "komponen/paginasi.html" %}
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: templates/stok/menipis.html dari tahap-4 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Stok menipis</h1>
  <p>Produk aktif yang stoknya sama dengan atau di bawah stok minimum. Saatnya membeli ulang.</p>
</hgroup>
{% if produk.is_empty() %}
<p>Semua stok aman.</p>
{% else %}
<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr>
      <th>Produk</th><th>Kategori</th><th class="angka">Stok</th>
      <th class="angka">Minimum</th><th class="angka">Kurang</th><th></th>
    </tr>
  </thead>
  <tbody>
    {% for p in produk %}
    <tr>
      <td>{{ p.nama }}</td>
      <td>{{ p.label_kategori() }}</td>
      <td class="angka">{{ p.stok }} {{ p.satuan }}</td>
      <td class="angka">{{ p.stok_minimum }}</td>
      <td class="angka">{{ p.kekurangan() }}</td>
      <td><a href="/stok/masuk?produk_id={{ p.id }}" role="button" class="outline">Catat barang masuk</a></td>
    </tr>
    {% endfor %}
  </tbody>
</table>
</div>
{% endif %}
{% endblock %}
```
<!-- /berkas -->

**Buat `src/routes/stok.rs`:**

<!-- berkas: src/routes/stok.rs dari tahap-4 -->
```rust
//! Barang masuk, stok opname, riwayat mutasi, dan stok menipis.
//!
//! Halaman barang masuk dan stok opname memilih produk lewat pencarian `?q=`,
//! lalu tautan `?produk_id=` membuka form untuk produk itu, tanpa htmx.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use chrono::DateTime;
use chrono_tz::Tz;
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::Produk;
use crate::models::stok::{JenisMutasi, MutasiStok};
use crate::models::{MAKS_HARGA, MAKS_STOK};
use crate::services;
use crate::services::produk::{FilterKategori, FilterProduk, FilterStatus};
use crate::services::stok::{FilterMutasi, HasilPenyesuaian};
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::util::waktu;
use crate::views::{Layout, Paginasi, filters, nomor_halaman, render};

/// Parameter halaman pemilihan produk: `?q=` untuk mencari, `?produk_id=` untuk memilih.
#[derive(Debug, Default, Deserialize)]
pub struct ParamPilihProduk {
    q: Option<String>,
    produk_id: Option<String>,
    pesan: Option<String>,
}

/// Hasil pencarian produk dan produk yang dipilih (jika ada).
async fn pilih_produk(
    state: &AppState,
    param: &ParamPilihProduk,
) -> Result<(String, Vec<Produk>, Option<Produk>), AppError> {
    let q = param.q.clone().unwrap_or_default();
    let produk = match param.produk_id.as_deref().map(str::parse::<i64>) {
        Some(Ok(id)) => Some(services::produk::ambil(&state.db, id).await?),
        _ => None,
    };
    let hasil = if produk.is_none() && !q.trim().is_empty() {
        let filter = FilterProduk {
            kata: q.clone(),
            kategori: FilterKategori::Semua,
            status: FilterStatus::Semua,
        };
        services::produk::cari(&state.db, &filter, 1).await?.isi
    } else {
        Vec::new()
    };
    Ok((q, hasil, produk))
}

// ---------------------------------------------------------------------------
// Barang masuk (semua peran)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MasukForm {
    produk_id: String,
    jumlah: String,
    harga_beli: String,
    catatan: String,
}

/// Data barang masuk yang sudah divalidasi.
struct DataMasuk {
    produk_id: i64,
    jumlah: i32,
    harga_beli_baru: Option<i64>,
    catatan: String,
}

impl MasukForm {
    fn validasi(&self) -> Result<DataMasuk, Vec<ErrorField>> {
        let mut error = Vec::new();
        let produk_id = self
            .produk_id
            .trim()
            .parse::<i64>()
            .map_err(|_| error.push(ErrorField::baru("produk_id", "Pilih produk")))
            .ok();
        let jumlah = validasi::bilangan(&self.jumlah, 1, MAKS_STOK)
            .map_err(|p| error.push(ErrorField::baru("jumlah", p)))
            .ok();
        let harga_beli_baru = if self.harga_beli.trim().is_empty() {
            Some(None)
        } else {
            validasi::uang(&self.harga_beli, MAKS_HARGA)
                .map(Some)
                .map_err(|p| error.push(ErrorField::baru("harga_beli", p)))
                .ok()
        };
        let catatan = validasi::teks_opsional(&self.catatan, 200)
            .map_err(|p| error.push(ErrorField::baru("catatan", p)))
            .ok();

        match (produk_id, jumlah, harga_beli_baru, catatan) {
            (Some(produk_id), Some(jumlah), Some(harga_beli_baru), Some(catatan)) => {
                Ok(DataMasuk {
                    produk_id,
                    jumlah,
                    harga_beli_baru,
                    catatan,
                })
            }
            _ => Err(error),
        }
    }
}

#[derive(Template)]
#[template(path = "stok/masuk.html")]
struct HalamanMasuk {
    layout: Layout,
    q: String,
    hasil: Vec<Produk>,
    produk: Option<Produk>,
    form: MasukForm,
    error: ErrorForm,
}

/// `GET /stok/masuk?q=&produk_id=`
pub async fn halaman_masuk(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Query(param): Query<ParamPilihProduk>,
) -> Result<impl IntoResponse, AppError> {
    let (q, hasil, produk) = pilih_produk(&state, &param).await?;
    render(&HalamanMasuk {
        layout: Layout::baru("Barang masuk", "stok", &pengguna)
            .dengan_pesan(param.pesan.as_deref()),
        q,
        hasil,
        produk,
        form: MasukForm::default(),
        error: ErrorForm::default(),
    })
}

/// `POST /stok/masuk`
pub async fn catat_masuk(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(form): Form<MasukForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok(data) => {
            match services::stok::barang_masuk(
                &state.db,
                data.produk_id,
                data.jumlah,
                data.harga_beli_baru,
                &data.catatan,
                pengguna.id,
            )
            .await
            {
                Ok(_) => return Ok(Redirect::to("/stok/masuk?pesan=stok-masuk").into_response()),
                Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => {
                    vec![ErrorField::baru("jumlah", pesan)]
                }
                Err(e) => return Err(e),
            }
        }
        Err(error) => error,
    };

    let produk = match form.produk_id.trim().parse::<i64>() {
        Ok(id) => Some(services::produk::ambil(&state.db, id).await?),
        Err(_) => None,
    };
    let html = render(&HalamanMasuk {
        layout: Layout::baru("Barang masuk", "stok", &pengguna),
        q: String::new(),
        hasil: Vec::new(),
        produk,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

// ---------------------------------------------------------------------------
// Penyesuaian / stok opname (pemilik)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PenyesuaianForm {
    produk_id: String,
    stok_fisik: String,
    alasan: String,
}

impl PenyesuaianForm {
    fn validasi(&self) -> Result<(i64, i32, String), Vec<ErrorField>> {
        let mut error = Vec::new();
        let produk_id = self
            .produk_id
            .trim()
            .parse::<i64>()
            .map_err(|_| error.push(ErrorField::baru("produk_id", "Pilih produk")))
            .ok();
        let stok_fisik = validasi::bilangan(&self.stok_fisik, 0, MAKS_STOK)
            .map_err(|p| error.push(ErrorField::baru("stok_fisik", p)))
            .ok();
        let alasan = validasi::teks_wajib(&self.alasan, 200)
            .map_err(|p| error.push(ErrorField::baru("alasan", p)))
            .ok();
        match (produk_id, stok_fisik, alasan) {
            (Some(id), Some(stok), Some(alasan)) => Ok((id, stok, alasan)),
            _ => Err(error),
        }
    }
}

#[derive(Template)]
#[template(path = "stok/penyesuaian.html")]
struct HalamanPenyesuaian {
    layout: Layout,
    q: String,
    hasil: Vec<Produk>,
    produk: Option<Produk>,
    form: PenyesuaianForm,
    error: ErrorForm,
}

/// `GET /stok/penyesuaian?q=&produk_id=`
pub async fn halaman_penyesuaian(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPilihProduk>,
) -> Result<impl IntoResponse, AppError> {
    let (q, hasil, produk) = pilih_produk(&state, &param).await?;
    render(&HalamanPenyesuaian {
        layout: Layout::baru("Stok opname", "stok", &pemilik).dengan_pesan(param.pesan.as_deref()),
        q,
        hasil,
        produk,
        form: PenyesuaianForm::default(),
        error: ErrorForm::default(),
    })
}

/// `POST /stok/penyesuaian`
pub async fn catat_penyesuaian(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<PenyesuaianForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok((produk_id, stok_fisik, alasan)) => {
            match services::stok::sesuaikan_stok(
                &state.db, produk_id, stok_fisik, &alasan, pemilik.id,
            )
            .await
            {
                Ok(HasilPenyesuaian::TidakBerubah) => {
                    return Ok(Redirect::to("/stok/penyesuaian?pesan=stok-sama").into_response());
                }
                Ok(HasilPenyesuaian::Disesuaikan { .. }) => {
                    return Ok(
                        Redirect::to("/stok/penyesuaian?pesan=stok-disesuaikan").into_response()
                    );
                }
                Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => {
                    vec![ErrorField::baru("stok_fisik", pesan)]
                }
                Err(e) => return Err(e),
            }
        }
        Err(error) => error,
    };

    let produk = match form.produk_id.trim().parse::<i64>() {
        Ok(id) => Some(services::produk::ambil(&state.db, id).await?),
        Err(_) => None,
    };
    let html = render(&HalamanPenyesuaian {
        layout: Layout::baru("Stok opname", "stok", &pemilik),
        q: String::new(),
        hasil: Vec::new(),
        produk,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

// ---------------------------------------------------------------------------
// Riwayat mutasi (pemilik)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
pub struct ParamMutasi {
    produk: Option<String>,
    jenis: Option<String>,
    dari: Option<String>,
    sampai: Option<String>,
    hal: Option<String>,
}

/// Satu baris riwayat dengan waktu yang sudah dikonversi ke zona toko.
pub struct MutasiTampil {
    m: MutasiStok,
    waktu: DateTime<Tz>,
}

#[derive(Template)]
#[template(path = "stok/mutasi.html")]
struct HalamanMutasi {
    layout: Layout,
    produk: Option<Produk>,
    jenis: String,
    dari: String,
    sampai: String,
    pilihan_jenis: [JenisMutasi; 5],
    mutasi: Vec<MutasiTampil>,
    paginasi: Paginasi,
}

/// `GET /stok/mutasi?produk=&jenis=&dari=&sampai=&hal=`
pub async fn riwayat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamMutasi>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let produk_id = param.produk.as_deref().and_then(|t| t.parse::<i64>().ok());
    let jenis = param
        .jenis
        .as_deref()
        .and_then(|t| t.parse::<JenisMutasi>().ok());
    let dari = param.dari.as_deref().and_then(waktu::parse_tanggal);
    let sampai = param.sampai.as_deref().and_then(waktu::parse_tanggal);

    let filter = FilterMutasi {
        produk_id,
        jenis,
        dari: dari.map(|d| waktu::awal_hari_utc(d, zona)),
        sampai: sampai.map(|s| waktu::rentang_utc(s, s, zona).1),
    };
    let hal = nomor_halaman(param.hal.as_deref());
    let hasil = services::stok::riwayat_mutasi(&state.db, &filter, hal).await?;

    let produk = match produk_id {
        Some(id) => Some(services::produk::ambil(&state.db, id).await?),
        None => None,
    };
    let isian_produk = produk_id.map(|id| id.to_string()).unwrap_or_default();
    let isian_jenis = jenis.map(|j| j.as_str().to_string()).unwrap_or_default();
    let isian_dari = dari.map(|d| d.to_string()).unwrap_or_default();
    let isian_sampai = sampai.map(|s| s.to_string()).unwrap_or_default();
    let paginasi = Paginasi::baru(
        "/stok/mutasi",
        &[
            ("produk", &isian_produk),
            ("jenis", &isian_jenis),
            ("dari", &isian_dari),
            ("sampai", &isian_sampai),
        ],
        hasil.hal,
        hasil.ada_berikutnya,
    );

    let mutasi = hasil
        .isi
        .into_iter()
        .map(|m| MutasiTampil {
            waktu: waktu::ke_zona_toko(m.dibuat_pada, zona),
            m,
        })
        .collect();

    render(&HalamanMutasi {
        layout: Layout::baru("Riwayat mutasi stok", "stok", &pemilik),
        produk,
        jenis: isian_jenis,
        dari: isian_dari,
        sampai: isian_sampai,
        pilihan_jenis: JenisMutasi::SEMUA,
        mutasi,
        paginasi,
    })
}

// ---------------------------------------------------------------------------
// Stok menipis (semua peran)
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "stok/menipis.html")]
struct HalamanMenipis {
    layout: Layout,
    produk: Vec<Produk>,
}

/// `GET /stok/menipis`
pub async fn menipis(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
) -> Result<impl IntoResponse, AppError> {
    render(&HalamanMenipis {
        layout: Layout::baru("Stok menipis", "stok", &pengguna),
        produk: services::stok::produk_menipis(&state.db).await?,
    })
}
```
<!-- /berkas -->

- **Hak akses.** Barang masuk dan stok menipis memakai `PenggunaLogin`, jadi
  kasir juga bisa mencatat barang yang datang. Stok opname dan riwayat mutasi
  memakai `Pemilik`.
- **`match` pada hasil service** di `catat_penyesuaian`:

  ```rust
  // src/routes/stok.rs
  Ok(HasilPenyesuaian::TidakBerubah) => {
  ```

  Setiap varian `HasilPenyesuaian` punya cabang sendiri, dan cabang
  `Err(AppError::Validasi(pesan) | AppError::Konflik(pesan))` menangkap dua
  varian error sekaligus. Pola `A | B` boleh dipakai asalkan keduanya mengikat
  variabel dengan nama dan tipe yang sama.
- **Membaca filter riwayat.** `riwayat` mengubah isian URL yang serba teks
  menjadi `FilterMutasi` dengan `and_then`, `map`, dan `unwrap_or_default`.
  Isian yang tidak sah (misalnya tanggal salah ketik) diabaikan, tidak membuat
  halaman error.

## Langkah 4 — Router dan menu

**Ganti isi `src/routes/mod.rs`:**

<!-- beda: src/routes/mod.rs tahap-3..tahap-4 -->
```diff
@@ -21,6 +21,7 @@ pub mod kasir;
 pub mod kategori;
 pub mod pengguna;
 pub mod produk;
+pub mod stok;
 
 /// Isian form tombol aktif/nonaktif yang dipakai beberapa halaman.
 #[derive(serde::Deserialize)]
@@ -76,6 +77,17 @@ pub fn router(state: AppState) -> Router {
         .route("/kategori", get(kategori::daftar).post(kategori::buat))
         .route("/kategori/{id}", post(kategori::ganti_nama))
         .route("/kategori/{id}/hapus", post(kategori::hapus))
+        // Tahap 4
+        .route(
+            "/stok/masuk",
+            get(stok::halaman_masuk).post(stok::catat_masuk),
+        )
+        .route(
+            "/stok/penyesuaian",
+            get(stok::halaman_penyesuaian).post(stok::catat_penyesuaian),
+        )
+        .route("/stok/mutasi", get(stok::riwayat))
+        .route("/stok/menipis", get(stok::menipis))
         .fallback(error::tidak_ditemukan)
         // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
         // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/mod.rs dari tahap-4 -->
```rust
//! Daftar rute aplikasi dan middleware yang membungkusnya.
//!
//! Lapisan `routes` membaca input, memeriksa hak akses, memanggil service, lalu
//! merender template. Lapisan ini tidak menulis SQL.

use axum::Router;
use axum::middleware;
use axum::routing::{get, post};
use tower_http::services::ServeDir;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::state::AppState;
use crate::{auth as autentikasi, error};

pub mod akun;
pub mod auth;
pub mod beranda;
pub mod dasbor;
pub mod kasir;
pub mod kategori;
pub mod pengguna;
pub mod produk;
pub mod stok;

/// Isian form tombol aktif/nonaktif yang dipakai beberapa halaman.
#[derive(serde::Deserialize)]
pub struct AktifForm {
    /// Status tujuan: `true` untuk mengaktifkan, `false` untuk menonaktifkan.
    /// Mengirim status tujuan (bukan "balikkan status") membuat klik ganda aman.
    pub aktif: String,
}

impl AktifForm {
    pub fn nilai(&self) -> bool {
        self.aktif == "true"
    }
}

/// Menyusun seluruh rute beserta middleware-nya.
pub fn router(state: AppState) -> Router {
    let file_statis = ServeDir::new(&state.config.static_dir);

    // Mencatat setiap request (metode, path, status, durasi) di level INFO.
    // Header tidak ikut dicatat, sehingga cookie sesi tidak masuk log.
    let trace = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    Router::new()
        // Tahap 1
        .route("/health", get(beranda::health))
        .nest_service("/static", file_statis)
        // Tahap 2
        .route("/", get(beranda::index))
        .route("/login", get(auth::halaman_login).post(auth::proses_login))
        .route("/logout", post(auth::logout))
        .route(
            "/akun/password",
            get(akun::halaman_password).post(akun::ganti_password),
        )
        .route("/dasbor", get(dasbor::index))
        .route("/kasir", get(kasir::layar))
        .route("/pengguna", get(pengguna::daftar).post(pengguna::buat))
        .route("/pengguna/baru", get(pengguna::form_baru))
        .route("/pengguna/{id}/aktif", post(pengguna::atur_aktif))
        .route(
            "/pengguna/{id}/reset-password",
            post(pengguna::reset_password),
        )
        // Tahap 3
        .route("/produk", get(produk::daftar).post(produk::buat))
        .route("/produk/baru", get(produk::form_baru))
        .route("/produk/{id}/ubah", get(produk::form_ubah))
        .route("/produk/{id}", post(produk::ubah))
        .route("/produk/{id}/aktif", post(produk::atur_aktif))
        .route("/kategori", get(kategori::daftar).post(kategori::buat))
        .route("/kategori/{id}", post(kategori::ganti_nama))
        .route("/kategori/{id}/hapus", post(kategori::hapus))
        // Tahap 4
        .route(
            "/stok/masuk",
            get(stok::halaman_masuk).post(stok::catat_masuk),
        )
        .route(
            "/stok/penyesuaian",
            get(stok::halaman_penyesuaian).post(stok::catat_penyesuaian),
        )
        .route("/stok/mutasi", get(stok::riwayat))
        .route("/stok/menipis", get(stok::menipis))
        .fallback(error::tidak_ditemukan)
        // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
        // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            autentikasi::cek_origin,
        ))
        .layer(middleware::from_fn(error::tampilkan_error))
        .layer(trace)
        .with_state(state)
}
```
<!-- /berkas -->

</details>

**Ganti isi `templates/komponen/nav.html`:** pemilik mendapat menu tarik-turun
Stok, sedangkan kasir hanya mendapat tautan Barang Masuk.

<!-- beda: templates/komponen/nav.html tahap-3..tahap-4 -->
```diff
@@ -11,6 +11,21 @@
       <li><a href="/kasir" {% if layout.menu == "kasir" %}aria-current="page"{% endif %}>Kasir</a></li>
       <li><a href="/produk" {% if layout.menu == "produk" %}aria-current="page"{% endif %}>Produk</a></li>
       {% if p.adalah_pemilik() %}
+      <li>
+        <details class="dropdown">
+          <summary {% if layout.menu == "stok" %}aria-current="page"{% endif %}>Stok</summary>
+          <ul>
+            <li><a href="/stok/masuk">Barang masuk</a></li>
+            <li><a href="/stok/penyesuaian">Stok opname</a></li>
+            <li><a href="/stok/mutasi">Riwayat mutasi</a></li>
+            <li><a href="/stok/menipis">Stok menipis</a></li>
+          </ul>
+        </details>
+      </li>
+      {% else %}
+      <li><a href="/stok/masuk" {% if layout.menu == "stok" %}aria-current="page"{% endif %}>Barang Masuk</a></li>
+      {% endif %}
+      {% if p.adalah_pemilik() %}
       <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
       {% endif %}
     </ul>
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>templates/komponen/nav.html</code> setelah diubah</summary>

<!-- berkas: templates/komponen/nav.html dari tahap-4 -->
```html
<header class="container tidak-dicetak">
  <nav>
    <ul>
      <li><a href="/" class="merek"><strong>Kasir UMKM</strong></a></li>
    </ul>
    {% if let Some(p) = layout.pengguna %}
    <ul>
      {% if p.adalah_pemilik() %}
      <li><a href="/dasbor" {% if layout.menu == "dasbor" %}aria-current="page"{% endif %}>Dasbor</a></li>
      {% endif %}
      <li><a href="/kasir" {% if layout.menu == "kasir" %}aria-current="page"{% endif %}>Kasir</a></li>
      <li><a href="/produk" {% if layout.menu == "produk" %}aria-current="page"{% endif %}>Produk</a></li>
      {% if p.adalah_pemilik() %}
      <li>
        <details class="dropdown">
          <summary {% if layout.menu == "stok" %}aria-current="page"{% endif %}>Stok</summary>
          <ul>
            <li><a href="/stok/masuk">Barang masuk</a></li>
            <li><a href="/stok/penyesuaian">Stok opname</a></li>
            <li><a href="/stok/mutasi">Riwayat mutasi</a></li>
            <li><a href="/stok/menipis">Stok menipis</a></li>
          </ul>
        </details>
      </li>
      {% else %}
      <li><a href="/stok/masuk" {% if layout.menu == "stok" %}aria-current="page"{% endif %}>Barang Masuk</a></li>
      {% endif %}
      {% if p.adalah_pemilik() %}
      <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
      {% endif %}
    </ul>
    <ul>
      <li><a href="/akun/password" {% if layout.menu == "akun" %}aria-current="page"{% endif %} title="Ganti password">{{ p.nama }} ({{ p.peran }})</a></li>
      <li>
        <form method="post" action="/logout">
          <button type="submit" class="secondary outline">Keluar</button>
        </form>
      </li>
    </ul>
    {% endif %}
  </nav>
</header>
```
<!-- /berkas -->

</details>

**Ganti isi `templates/produk/_baris.html`:** tambahkan tautan Riwayat di setiap
produk.

<!-- beda: templates/produk/_baris.html tahap-3..tahap-4 -->
```diff
@@ -17,6 +17,7 @@
   <td>
     <div class="aksi-baris">
       <a href="/produk/{{ p.id }}/ubah" role="button" class="outline">Ubah</a>
+      <a href="/stok/mutasi?produk={{ p.id }}" role="button" class="secondary outline">Riwayat</a>
       <form method="post" action="/produk/{{ p.id }}/aktif"
             hx-post="/produk/{{ p.id }}/aktif" hx-target="closest tr" hx-swap="outerHTML"
             {% if p.aktif %}hx-confirm="Nonaktifkan {{ p.nama }}? Produk tidak akan muncul di layar kasir."{% endif %}>
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>templates/produk/_baris.html</code> setelah diubah</summary>

<!-- berkas: templates/produk/_baris.html dari tahap-4 -->
```html
<tr id="produk-{{ p.id }}">
  <td>
    {{ p.nama }}
    {% if let Some(barcode) = p.barcode %}<br><small>{{ barcode }}</small>{% endif %}
  </td>
  <td>{{ p.label_kategori() }}</td>
  <td class="angka">{{ p.harga_jual|rupiah }}</td>
  {% if boleh_kelola %}<td class="angka">{{ p.harga_beli|rupiah }}</td>{% endif %}
  <td class="angka">
    {{ p.stok }} {{ p.satuan }}
    {% if p.menipis() %}<br><span class="badge badge-menipis">menipis</span>{% endif %}
  </td>
  <td>
    {% if p.aktif %}<span class="badge badge-aktif">Aktif</span>{% else %}<span class="badge badge-nonaktif">Nonaktif</span>{% endif %}
  </td>
  {% if boleh_kelola %}
  <td>
    <div class="aksi-baris">
      <a href="/produk/{{ p.id }}/ubah" role="button" class="outline">Ubah</a>
      <a href="/stok/mutasi?produk={{ p.id }}" role="button" class="secondary outline">Riwayat</a>
      <form method="post" action="/produk/{{ p.id }}/aktif"
            hx-post="/produk/{{ p.id }}/aktif" hx-target="closest tr" hx-swap="outerHTML"
            {% if p.aktif %}hx-confirm="Nonaktifkan {{ p.nama }}? Produk tidak akan muncul di layar kasir."{% endif %}>
        {% if p.aktif %}
        <input type="hidden" name="aktif" value="false">
        <button type="submit" class="secondary outline">Nonaktifkan</button>
        {% else %}
        <input type="hidden" name="aktif" value="true">
        <button type="submit" class="outline">Aktifkan</button>
        {% endif %}
      </form>
    </div>
  </td>
  {% endif %}
</tr>
```
<!-- /berkas -->

</details>

**Periksa:**

```bash
cargo check
cargo run
```

<!-- uji: cargo build -->

Login sebagai pemilik, lalu:

1. **Stok → Barang masuk**: cari produk, pilih, isi jumlah 5. Stok bertambah.
2. **Stok → Stok opname**: pilih produk yang sama, isi stok fisik yang berbeda
   beserta alasannya. Coba juga isi angka yang sama dengan stok sistem: pesannya
   "tidak ada perubahan", dan tidak ada mutasi baru.
3. **Stok → Riwayat mutasi**: ketiga perubahan tadi tercatat. Coba saring per
   jenis dan tanggal.
4. **Stok → Stok menipis**: produk yang stoknya di bawah stok minimum.

## Langkah 5 — Tes

**Buat `tests/stok.rs`:**

<!-- berkas: tests/stok.rs dari tahap-4 -->
```rust
//! Tes Tahap 4: barang masuk, stok opname, riwayat mutasi, stok menipis.

mod common;

use axum::http::StatusCode;
use chrono::{TimeZone, Utc};
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::stok::JenisMutasi;
use kasir_umkm::services::produk;
use kasir_umkm::services::stok::{self, FilterMutasi, HasilPenyesuaian};
use kasir_umkm::util::waktu;
use sqlx::PgPool;

/// Memeriksa invarian: stok = Σ mutasi, dan setiap `stok_setelah` sama dengan
/// jumlah berjalan mutasi sampai baris itu.
async fn periksa_invarian(db: &PgPool, produk_id: i64) {
    assert_eq!(
        i64::from(stok_produk(db, produk_id).await),
        total_mutasi(db, produk_id).await,
        "stok harus sama dengan jumlah seluruh mutasi"
    );
    let baris: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT jumlah, stok_setelah FROM mutasi_stok WHERE produk_id = $1 ORDER BY id",
    )
    .bind(produk_id)
    .fetch_all(db)
    .await
    .unwrap();
    let mut berjalan = 0;
    for (jumlah, stok_setelah) in baris {
        berjalan += jumlah;
        assert_eq!(stok_setelah, berjalan);
    }
}

#[sqlx::test]
async fn invarian_stok_setelah_operasi_campuran(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kasir = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Gula pasir 1 kg", 18000, 10, pemilik).await;

    stok::barang_masuk(&db, id, 5, None, "Supplier A", kasir)
        .await
        .unwrap();
    let hasil = stok::sesuaikan_stok(&db, id, 12, "Rusak 3", pemilik)
        .await
        .unwrap();
    assert_eq!(
        hasil,
        HasilPenyesuaian::Disesuaikan {
            selisih: -3,
            stok_setelah: 12
        }
    );
    stok::barang_masuk(&db, id, 7, Some(16500), "", kasir)
        .await
        .unwrap();

    let mut tx = db.begin().await.unwrap();
    stok::ubah_stok(&mut tx, id, -4, JenisMutasi::Penjualan, None, kasir, "")
        .await
        .unwrap();
    tx.commit().await.unwrap();

    // Penjualan yang melebihi stok gagal dan tidak meninggalkan jejak.
    let mut tx = db.begin().await.unwrap();
    assert!(
        stok::ubah_stok(&mut tx, id, -100, JenisMutasi::Penjualan, None, kasir, "")
            .await
            .is_err()
    );
    drop(tx);

    let hasil = stok::sesuaikan_stok(&db, id, 15, "Hitung ulang", pemilik)
        .await
        .unwrap();
    assert_eq!(hasil, HasilPenyesuaian::TidakBerubah);

    assert_eq!(stok_produk(&db, id).await, 15);
    periksa_invarian(&db, id).await;
    assert_eq!(produk::ambil(&db, id).await.unwrap().harga_beli, 16500);
}

#[sqlx::test]
async fn penyesuaian_selisih_nol_tidak_mencatat_apa_pun(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Beras 5 kg", 78000, 10, pemilik).await;
    let hasil = stok::sesuaikan_stok(&db, id, 10, "Cek rutin", pemilik)
        .await
        .unwrap();
    assert_eq!(hasil, HasilPenyesuaian::TidakBerubah);
    let jumlah: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mutasi_stok WHERE jenis = 'penyesuaian'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(jumlah, 0);

    // Lewat form, pemilik mendapat pesan "tidak ada perubahan".
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let body = format!("produk_id={id}&stok_fisik=10&alasan=Cek");
    let respons = kirim(&app, post_form("/stok/penyesuaian", &body, Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/stok/penyesuaian?pesan=stok-sama")
    );
}

#[sqlx::test]
async fn stok_fisik_negatif_dan_alasan_kosong_ditolak(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Telur ayam", 2500, 30, pemilik).await;

    let hasil = stok::sesuaikan_stok(&db, id, -1, "Salah", pemilik).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
    let hasil = stok::sesuaikan_stok(&db, id, 5, "  ", pemilik).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));

    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let body = format!("produk_id={id}&stok_fisik=-5&alasan=");
    let respons = kirim(&app, post_form("/stok/penyesuaian", &body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Harus antara 0 dan"));
    assert!(respons.body.contains("Wajib diisi"));
    assert_eq!(stok_produk(&db, id).await, 30);
}

#[sqlx::test]
async fn barang_masuk_menolak_jumlah_nol_dan_memperbarui_harga_beli_opsional(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Minyak goreng 1 L", 21000, 5, pemilik).await;
    let harga_awal = produk::ambil(&db, id).await.unwrap().harga_beli;

    assert!(matches!(
        stok::barang_masuk(&db, id, 0, None, "", pemilik).await,
        Err(AppError::Validasi(_))
    ));

    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let body = format!("produk_id={id}&jumlah=0&harga_beli=&catatan=");
    let respons = kirim(&app, post_form("/stok/masuk", &body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Harga beli kosong: harga lama tetap.
    let body = format!("produk_id={id}&jumlah=6&harga_beli=&catatan=Toko+grosir");
    let respons = kirim(&app, post_form("/stok/masuk", &body, Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/stok/masuk?pesan=stok-masuk")
    );
    let p = produk::ambil(&db, id).await.unwrap();
    assert_eq!((p.stok, p.harga_beli), (11, harga_awal));

    // Harga beli diisi: ikut diperbarui.
    let body = format!("produk_id={id}&jumlah=1&harga_beli=Rp+19.500&catatan=");
    kirim(&app, post_form("/stok/masuk", &body, Some(&cookie))).await;
    assert_eq!(produk::ambil(&db, id).await.unwrap().harga_beli, 19500);
}

#[sqlx::test]
async fn riwayat_mutasi_menampilkan_nama_pengguna_yang_benar(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Kopi sachet", 1500, 0, pemilik).await;

    let body = format!("produk_id={id}&jumlah=20&harga_beli=&catatan=Dari+agen");
    kirim(&app, post_form("/stok/masuk", &body, Some(&cookie_kasir))).await;
    let body = format!("produk_id={id}&stok_fisik=18&alasan=Sobek+2");
    kirim(
        &app,
        post_form("/stok/penyesuaian", &body, Some(&cookie_pemilik)),
    )
    .await;

    let respons = kirim(
        &app,
        get_dengan(&format!("/stok/mutasi?produk={id}"), &cookie_pemilik),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Nama kasir1"));
    assert!(respons.body.contains("Dari agen"));
    assert!(respons.body.contains("Nama pemilik"));
    assert!(respons.body.contains("Sobek 2"));
    assert!(respons.body.contains("-2"));

    let filter = FilterMutasi {
        produk_id: Some(id),
        jenis: Some(JenisMutasi::Masuk),
        ..FilterMutasi::default()
    };
    let hasil = stok::riwayat_mutasi(&db, &filter, 1).await.unwrap();
    assert_eq!(hasil.isi.len(), 1);
    assert_eq!(hasil.isi[0].nama_pengguna, "Nama kasir1");
}

#[sqlx::test]
async fn filter_tanggal_mutasi_memakai_zona_waktu_toko(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Roti tawar", 16000, 5, pemilik).await;
    // 3 Des 17.30 UTC = 4 Des 00.30 WIB.
    let waktu_mutasi = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
    sqlx::query("UPDATE mutasi_stok SET dibuat_pada = $1 WHERE produk_id = $2")
        .bind(waktu_mutasi)
        .bind(id)
        .execute(&db)
        .await
        .unwrap();

    let zona = chrono_tz::Asia::Jakarta;
    let cari = |tanggal: &str| {
        let t = waktu::parse_tanggal(tanggal).unwrap();
        let (dari, sampai) = waktu::rentang_utc(t, t, zona);
        FilterMutasi {
            dari: Some(dari),
            sampai: Some(sampai),
            ..FilterMutasi::default()
        }
    };
    let tanggal_4 = stok::riwayat_mutasi(&db, &cari("2026-12-04"), 1)
        .await
        .unwrap();
    assert_eq!(tanggal_4.isi.len(), 1);
    let tanggal_3 = stok::riwayat_mutasi(&db, &cari("2026-12-03"), 1)
        .await
        .unwrap();
    assert!(tanggal_3.isi.is_empty());

    // Lewat halaman, waktu ditampilkan dalam WIB.
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let respons = kirim(
        &app,
        get_dengan("/stok/mutasi?dari=2026-12-04&sampai=2026-12-04", &cookie),
    )
    .await;
    assert!(respons.body.contains("04/12/2026 00:30"));
}

#[sqlx::test]
async fn stok_menipis_hanya_produk_aktif_di_bawah_minimum(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, _) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("Gula pasir", 18000);
    data.stok_minimum = 10;
    produk::buat(&db, &data, 3, pemilik).await.unwrap();
    data.nama = "Tepung terigu".to_string();
    produk::buat(&db, &data, 10, pemilik).await.unwrap(); // sama dengan minimum
    data.nama = "Beras".to_string();
    produk::buat(&db, &data, 50, pemilik).await.unwrap();
    data.nama = "Produk lama".to_string();
    let lama = produk::buat(&db, &data, 1, pemilik).await.unwrap();
    produk::atur_aktif(&db, lama, false).await.unwrap();

    let daftar = stok::produk_menipis(&db).await.unwrap();
    let nama: Vec<&str> = daftar.iter().map(|p| p.nama.as_str()).collect();
    assert_eq!(nama, vec!["Gula pasir", "Tepung terigu"]);
    assert_eq!(daftar[0].kekurangan(), 7);

    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let respons = kirim(&app, get_dengan("/stok/menipis", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Gula pasir"));
    assert!(!respons.body.contains("Beras"));
}

#[sqlx::test]
async fn hak_akses_halaman_stok(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Korek api", 1000, 10, pemilik).await;

    for uri in ["/stok/masuk", "/stok/masuk?q=korek", "/stok/menipis"] {
        let respons = kirim(&app, get_dengan(uri, &cookie_kasir)).await;
        assert_eq!(respons.status, StatusCode::OK, "kasir {uri}");
    }
    let respons = kirim(
        &app,
        get_dengan(&format!("/stok/masuk?produk_id={id}"), &cookie_kasir),
    )
    .await;
    assert!(respons.body.contains("Jumlah masuk"));

    for uri in ["/stok/penyesuaian", "/stok/mutasi"] {
        let respons = kirim(&app, get_dengan(uri, &cookie_kasir)).await;
        assert_eq!(respons.status, StatusCode::FORBIDDEN, "kasir {uri}");
        let respons = kirim(&app, get_dengan(uri, &cookie_pemilik)).await;
        assert_eq!(respons.status, StatusCode::OK, "pemilik {uri}");
    }
    let body = format!("produk_id={id}&stok_fisik=1&alasan=x");
    let respons = kirim(
        &app,
        post_form("/stok/penyesuaian", &body, Some(&cookie_kasir)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    for uri in [
        "/stok/masuk",
        "/stok/penyesuaian",
        "/stok/mutasi",
        "/stok/menipis",
    ] {
        let respons = kirim(&app, get(uri)).await;
        assert_eq!(respons.header("location"), Some("/login"), "tamu {uri}");
    }
}
```
<!-- /berkas -->

Fungsi bantu `periksa_invarian` memeriksa dua hal: stok produk sama dengan jumlah
seluruh mutasinya, dan setiap `stok_setelah` sama dengan jumlah berjalan mutasi
sampai baris itu. Tes `invarian_stok_setelah_operasi_campuran` menjalankan stok
awal, barang masuk, opname, penjualan, penjualan yang gagal, dan opname tanpa
selisih, lalu memeriksa invarian. Penjualan yang gagal tidak boleh meninggalkan
baris mutasi.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

`tests/stok.rs` menambah `8 passed`.

## Langkah 6 — Pemeriksaan wajib dan commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git commit -m "Tahap 4: manajemen stok"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-4` seperti di Langkah 10 bab B1.

<!-- cocokkan: tahap-4 -->

## Kesalahan umum

- **`cannot borrow tx as mutable more than once`**: jangan menyimpan hasil
  `&mut *tx` ke variabel lalu memakai `tx` lagi. Tulis `&mut *tx` langsung di
  setiap pemanggilan `.execute(...)` atau `.fetch_...(...)`.
- **Filter tanggal "hari ini" kehilangan transaksi tengah malam**: tanggal
  dibandingkan langsung dengan `dibuat_pada::date` di SQL (yang memakai UTC).
  Selalu konversi dulu lewat `rentang_utc`.
- **`no method named from_local_datetime`**: tambahkan `use chrono::TimeZone;`.
  Method itu milik trait `TimeZone`, dan method trait hanya bisa dipanggil jika
  trait-nya di-`use`.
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
