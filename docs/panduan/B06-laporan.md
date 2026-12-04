# B6 — Riwayat, pembatalan, dan laporan (tag `tahap-6`)

Toko sudah berjualan; sekarang pemilik perlu mengaudit dan memahami angkanya.
Tahap ini menambah riwayat transaksi, pembatalan yang mengembalikan stok,
dasbor, laporan periode, dan ekspor CSV.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Agregasi dengan SQL dibanding dengan iterator | `per_hari` (SQL), `per_kategori` (`try_fold`) | [A7](A07-koleksi-dan-iterator.md) |
| `BTreeMap` (map yang terurut menurut kunci) | `per_hari` | [A7](A07-koleksi-dan-iterator.md) |
| `impl Iterator` sebagai nilai kembali | `Periode::semua_tanggal` | [A8](A08-trait-dan-generic.md) |
| Trait `Display` | `MetodeBayar`, `StatusTransaksi` (label di template dan CSV) | [A8](A08-trait-dan-generic.md) |
| `collect()` ke `Result<Vec<_>, _>` | `per_hari` | [A6](A06-error.md) |
| Generic sederhana | `Halaman<Transaksi>` | [A8](A08-trait-dan-generic.md) |
| `Option` berantai: `checked_mul(..).and_then(..)` | `buat_batang` | [A5](A05-struct-dan-enum.md) |

## Cara 1: mencoba hasil akhirnya dari tag

```bash
git checkout tahap-6
cargo run
```

- **Dasbor**: omzet, jumlah transaksi, rata-rata, dan laba kotor hari ini; grafik
  batang 7 hari; produk terlaris; stok menipis.
- **Transaksi**: riwayat dengan filter; detail; pemilik bisa membatalkan.
- **Laporan**: angka per periode, per kategori, per metode, per hari, dan
  **Ekspor CSV**.

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B5](B05-kasir.md). Untuk
mulai dari bab ini saja, ikuti petunjuk "Cara 2" di [B2](B02-login.md) dengan
tag `tahap-5`. Tahap ini tidak menambah migrasi.

## Langkah 1 — Periode laporan sebagai tipe

**Buat `src/models/laporan.rs`:**

<!-- berkas: src/models/laporan.rs dari tahap-6 -->
```rust
//! Struct hasil laporan penjualan dan periode laporan.

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;

use super::transaksi::MetodeBayar;
use crate::util::waktu;

/// Rentang laporan terpanjang, dalam hari.
pub const MAKS_HARI_LAPORAN: i64 = 366;

/// Periode laporan dalam tanggal lokal toko, `dari` dan `sampai` sama-sama ikut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Periode {
    pub dari: NaiveDate,
    pub sampai: NaiveDate,
}

impl Periode {
    /// Membuat periode yang sah: `dari` tidak setelah `sampai`, paling lama 366 hari.
    pub fn baru(dari: NaiveDate, sampai: NaiveDate) -> Result<Periode, String> {
        if dari > sampai {
            return Err("Tanggal awal tidak boleh setelah tanggal akhir".to_string());
        }
        let periode = Periode { dari, sampai };
        if periode.jumlah_hari() > MAKS_HARI_LAPORAN {
            return Err(format!(
                "Rentang laporan paling lama {MAKS_HARI_LAPORAN} hari"
            ));
        }
        Ok(periode)
    }

    /// Periode satu hari.
    pub fn satu_hari(tanggal: NaiveDate) -> Periode {
        Periode {
            dari: tanggal,
            sampai: tanggal,
        }
    }

    /// `jumlah` hari terakhir sampai dengan `tanggal` (ikut dihitung).
    pub fn hari_terakhir(tanggal: NaiveDate, jumlah: i64) -> Periode {
        Periode {
            dari: tanggal - TimeDelta::days(jumlah - 1),
            sampai: tanggal,
        }
    }

    pub fn jumlah_hari(&self) -> i64 {
        (self.sampai - self.dari).num_days() + 1
    }

    /// Batas UTC untuk SQL: `dibuat_pada >= awal AND dibuat_pada < akhir`.
    pub fn batas_utc(&self, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
        waktu::rentang_utc(self.dari, self.sampai, zona)
    }

    /// Setiap tanggal di periode ini, berurutan.
    pub fn semua_tanggal(&self) -> impl Iterator<Item = NaiveDate> {
        self.dari.iter_days().take(self.jumlah_hari() as usize)
    }
}

/// Angka utama penjualan: dipakai kartu dasbor dan laporan periode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RingkasanPenjualan {
    pub omzet: i64,
    pub jumlah_transaksi: i64,
    pub rata_rata: i64,
    pub laba_kotor: i64,
}

/// Penjualan satu hari (tanggal lokal toko).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenjualanHarian {
    pub tanggal: NaiveDate,
    pub omzet: i64,
    pub jumlah_transaksi: i64,
    pub laba_kotor: i64,
}

/// Produk menurut jumlah terjual dalam periode.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ProdukTerlaris {
    pub produk_id: i64,
    pub nama: String,
    pub jumlah: i64,
    /// Σ subtotal item (sebelum diskon transaksi).
    pub nilai: i64,
}

/// Nilai penjualan satu kategori (kategori produk saat ini).
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PenjualanKategori {
    pub nama_kategori: String,
    pub nilai: i64,
}

/// Rincian per kategori. Diskon dicatat terpisah agar
/// Σ nilai kategori − diskon sama dengan omzet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RincianKategori {
    pub baris: Vec<PenjualanKategori>,
    pub diskon: i64,
    pub total: i64,
}

/// Penjualan per metode bayar.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PenjualanMetode {
    #[sqlx(try_from = "String")]
    pub metode_bayar: MetodeBayar,
    pub jumlah_transaksi: i64,
    pub nilai: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tanggal(t: &str) -> NaiveDate {
        waktu::parse_tanggal(t).unwrap()
    }

    #[test]
    fn periode_divalidasi() {
        assert!(Periode::baru(tanggal("2026-12-05"), tanggal("2026-12-04")).is_err());
        let setahun = Periode::baru(tanggal("2026-01-01"), tanggal("2026-12-31")).unwrap();
        assert_eq!(setahun.jumlah_hari(), 365);
        // 2028 adalah tahun kabisat: 366 hari masih boleh, 367 tidak.
        assert!(Periode::baru(tanggal("2028-01-01"), tanggal("2028-12-31")).is_ok());
        assert!(Periode::baru(tanggal("2026-01-01"), tanggal("2027-01-02")).is_err());
    }

    #[test]
    fn tujuh_hari_terakhir() {
        let p = Periode::hari_terakhir(tanggal("2026-12-04"), 7);
        assert_eq!(p.dari, tanggal("2026-11-28"));
        let semua: Vec<NaiveDate> = p.semua_tanggal().collect();
        assert_eq!(semua.len(), 7);
        assert_eq!(semua[6], tanggal("2026-12-04"));
    }
}
```
<!-- /berkas -->

- Semua fungsi laporan menerima `&Periode`, bukan dua tanggal lepas. Periode yang
  terbalik atau lebih dari 366 hari ditolak sekali di `Periode::baru`, jadi
  fungsi lain tidak perlu memeriksanya lagi. Ini contoh "membuat keadaan salah
  tidak bisa ditulis": begitu ada `Periode`, isinya pasti sah.
- `semua_tanggal` mengembalikan `impl Iterator<Item = NaiveDate>`, artinya
  "sesuatu yang bisa diiterasi dan menghasilkan tanggal". Pemanggil tidak perlu
  tahu tipe aslinya yang panjang.

  ```rust
  // src/models/laporan.rs
  pub fn semua_tanggal(&self) -> impl Iterator<Item = NaiveDate> {
      self.dari.iter_days().take(self.jumlah_hari() as usize)
  }
  ```

- Struct hasil laporan (`RingkasanPenjualan`, `PenjualanHarian`, dan lainnya)
  hanya berisi data; perhitungannya ada di service.

**Ganti isi `src/models/mod.rs`:** tambahkan `pub mod laporan;`.

<!-- beda: src/models/mod.rs tahap-5..tahap-6 -->
```diff
@@ -1,6 +1,7 @@
 //! Struct data dan enum yang dipakai lapisan `routes` dan `services`.
 
 pub mod keranjang;
+pub mod laporan;
 pub mod pengaturan;
 pub mod pengguna;
 pub mod produk;
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/models/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/models/mod.rs dari tahap-6 -->
```rust
//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod keranjang;
pub mod laporan;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;
pub mod transaksi;

/// Jumlah baris per halaman untuk daftar panjang.
pub const BARIS_PER_HALAMAN: i64 = 50;

/// Batas atas harga satuan (Rp1 miliar). Dengan batas jumlah item, perkalian
/// harga × jumlah tetap jauh di bawah batas `i64`.
pub const MAKS_HARGA: i64 = 1_000_000_000;

/// Batas atas stok dan jumlah item dalam satu kali input.
pub const MAKS_STOK: i32 = 1_000_000;

/// Batas atas nominal diskon dan uang dibayar (Rp1 triliun).
pub const MAKS_NOMINAL: i64 = 1_000_000_000_000;

/// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
#[derive(Debug, thiserror::Error)]
#[error("nilai tidak dikenal: {0}")]
pub struct NilaiTidakDikenal(pub String);

/// Satu halaman hasil dari daftar panjang.
///
/// `T` adalah parameter *generic*: struct yang sama dipakai untuk halaman
/// produk, mutasi stok, maupun transaksi.
#[derive(Debug, Clone)]
pub struct Halaman<T> {
    pub isi: Vec<T>,
    pub hal: i64,
    pub ada_berikutnya: bool,
}

impl<T> Halaman<T> {
    /// Membentuk halaman dari hasil query yang mengambil satu baris lebih banyak
    /// dari `BARIS_PER_HALAMAN`. Baris ekstra itu hanya penanda bahwa masih ada
    /// halaman berikutnya, jadi dibuang.
    pub fn dari_baris(mut isi: Vec<T>, hal: i64) -> Halaman<T> {
        let batas = BARIS_PER_HALAMAN as usize;
        let ada_berikutnya = isi.len() > batas;
        isi.truncate(batas);
        Halaman {
            isi,
            hal,
            ada_berikutnya,
        }
    }
}

/// `OFFSET` SQL untuk nomor halaman tertentu (dimulai dari 1).
pub fn offset_halaman(hal: i64) -> i64 {
    (hal.max(1) - 1) * BARIS_PER_HALAMAN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halaman_membuang_baris_penanda() {
        let isi: Vec<i64> = (0..51).collect();
        let halaman = Halaman::dari_baris(isi, 1);
        assert_eq!(halaman.isi.len(), 50);
        assert!(halaman.ada_berikutnya);

        let sedikit = Halaman::dari_baris(vec![1, 2, 3], 2);
        assert!(!sedikit.ada_berikutnya);
        assert_eq!(offset_halaman(2), 50);
    }
}
```
<!-- /berkas -->

</details>

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `37 passed`: dua tes `Periode`.

## Langkah 2 — Riwayat dan pembatalan di service transaksi

**Ganti isi `src/services/transaksi.rs`:**

<!-- beda: src/services/transaksi.rs tahap-5..tahap-6 -->
```diff
@@ -7,7 +7,10 @@ use sqlx::PgPool;
 use crate::error::AppError;
 use crate::models::pengguna::PenggunaLogin;
 use crate::models::stok::JenisMutasi;
-use crate::models::transaksi::{MetodeBayar, Transaksi, TransaksiItem, format_nomor};
+use crate::models::transaksi::{
+    MetodeBayar, StatusTransaksi, Transaksi, TransaksiItem, format_nomor,
+};
+use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};
 use crate::services::stok;
 use crate::util::rupiah::format_rupiah;
 use crate::util::waktu;
@@ -255,6 +258,124 @@ pub async fn item(db: &PgPool, transaksi_id: i64) -> Result<Vec<TransaksiItem>,
     Ok(daftar)
 }
 
+/// Kriteria riwayat transaksi. Batas waktu dalam UTC; `sampai` eksklusif.
+#[derive(Debug, Clone, Default)]
+pub struct FilterTransaksi {
+    pub dari: Option<DateTime<Utc>>,
+    pub sampai: Option<DateTime<Utc>>,
+    pub kasir_id: Option<i64>,
+    pub status: Option<StatusTransaksi>,
+}
+
+/// Riwayat transaksi terbaru lebih dulu, 50 baris per halaman.
+///
+/// Untuk kasir, filter kasir selalu dipaksa menjadi dirinya sendiri, apa pun
+/// isi `filter.kasir_id`. Aturan ini ada di service, bukan hanya di tampilan.
+pub async fn daftar(
+    db: &PgPool,
+    filter: &FilterTransaksi,
+    pelihat: &PenggunaLogin,
+    hal: i64,
+) -> Result<Halaman<Transaksi>, AppError> {
+    let kasir_id = if pelihat.adalah_pemilik() {
+        filter.kasir_id
+    } else {
+        Some(pelihat.id)
+    };
+    let baris = sqlx::query_as::<_, Transaksi>(
+        "SELECT t.*, k.nama AS nama_kasir, b.nama AS nama_pembatal
+         FROM transaksi t
+         JOIN pengguna k ON k.id = t.kasir_id
+         LEFT JOIN pengguna b ON b.id = t.dibatalkan_oleh
+         WHERE ($1::timestamptz IS NULL OR t.dibuat_pada >= $1)
+           AND ($2::timestamptz IS NULL OR t.dibuat_pada < $2)
+           AND ($3::bigint IS NULL OR t.kasir_id = $3)
+           AND ($4::text IS NULL OR t.status = $4)
+         ORDER BY t.dibuat_pada DESC, t.id DESC
+         LIMIT $5 OFFSET $6",
+    )
+    .bind(filter.dari)
+    .bind(filter.sampai)
+    .bind(kasir_id)
+    .bind(filter.status.map(|s| s.as_str()))
+    .bind(BARIS_PER_HALAMAN + 1)
+    .bind(offset_halaman(hal))
+    .fetch_all(db)
+    .await?;
+    Ok(Halaman::dari_baris(baris, hal))
+}
+
+/// Membatalkan transaksi dan mengembalikan stok barangnya (bagian 8.4).
+///
+/// Hanya pemilik yang boleh membatalkan. Baris transaksi dikunci dengan
+/// `FOR UPDATE`, sehingga dua pembatalan bersamaan tidak bisa sama-sama lolos
+/// pemeriksaan status; yang kedua mendapat `Konflik` dan stok tidak bertambah lagi.
+pub async fn batalkan(
+    db: &PgPool,
+    id: i64,
+    alasan: &str,
+    pelaku: &PenggunaLogin,
+    sekarang: DateTime<Utc>,
+) -> Result<(), AppError> {
+    if !pelaku.adalah_pemilik() {
+        return Err(AppError::Terlarang);
+    }
+    let alasan = alasan.trim();
+    if alasan.is_empty() {
+        return Err(AppError::Validasi(
+            "Alasan pembatalan wajib diisi".to_string(),
+        ));
+    }
+
+    let mut tx = db.begin().await?;
+    let status: String =
+        sqlx::query_scalar("SELECT status FROM transaksi WHERE id = $1 FOR UPDATE")
+            .bind(id)
+            .fetch_optional(&mut *tx)
+            .await?
+            .ok_or(AppError::TidakDitemukan)?;
+    if status != StatusTransaksi::Selesai.as_str() {
+        return Err(AppError::Konflik(
+            "Transaksi ini sudah dibatalkan".to_string(),
+        ));
+    }
+
+    sqlx::query(
+        "UPDATE transaksi
+         SET status = 'batal', alasan_batal = $2, dibatalkan_oleh = $3, dibatalkan_pada = $4
+         WHERE id = $1",
+    )
+    .bind(id)
+    .bind(alasan)
+    .bind(pelaku.id)
+    .bind(sekarang)
+    .execute(&mut *tx)
+    .await?;
+
+    // Urut menurut produk_id, sama seperti `bayar`, agar tidak deadlock.
+    let item: Vec<(i64, i32)> = sqlx::query_as(
+        "SELECT produk_id, jumlah FROM transaksi_item WHERE transaksi_id = $1 ORDER BY produk_id, id",
+    )
+    .bind(id)
+    .fetch_all(&mut *tx)
+    .await?;
+    for (produk_id, jumlah) in item {
+        stok::ubah_stok(
+            &mut tx,
+            produk_id,
+            jumlah,
+            JenisMutasi::Pembatalan,
+            Some(id),
+            pelaku.id,
+            alasan,
+        )
+        .await?;
+    }
+
+    tx.commit().await?;
+    Ok(())
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/transaksi.rs</code> setelah diubah</summary>

<!-- berkas: src/services/transaksi.rs dari tahap-6 -->
```rust
//! Pembayaran (checkout) dan pembacaan transaksi.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::stok::JenisMutasi;
use crate::models::transaksi::{
    MetodeBayar, StatusTransaksi, Transaksi, TransaksiItem, format_nomor,
};
use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};
use crate::services::stok;
use crate::util::rupiah::format_rupiah;
use crate::util::waktu;

/// Isian pembayaran dari kasir, sudah dalam bentuk angka.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputBayar {
    pub diskon: i64,
    pub metode_bayar: MetodeBayar,
    /// Uang yang diserahkan pelanggan; hanya dipakai untuk metode tunai.
    pub dibayar: Option<i64>,
}

/// Hasil hitung pembayaran yang sudah lolos semua aturan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pembayaran {
    pub subtotal: i64,
    pub diskon: i64,
    pub total: i64,
    pub dibayar: i64,
    pub kembalian: i64,
}

/// Menghitung total dan kembalian sesuai aturan pembayaran (bagian 8.3).
///
/// Fungsi ini murni: tidak menyentuh database dan tidak tahu jam berapa
/// sekarang, sehingga mudah dites dan dipakai ulang oleh panel ringkasan.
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

    Ok(Pembayaran {
        subtotal,
        diskon: input.diskon,
        total,
        dibayar,
        kembalian,
    })
}

/// Item keranjang yang dikunci saat bayar, dengan harga jual dan harga beli terkini.
#[derive(Debug, sqlx::FromRow)]
struct ItemBayar {
    produk_id: i64,
    nama: String,
    harga_jual: i64,
    harga_beli: i64,
    stok: i32,
    aktif: bool,
    jumlah: i32,
}

fn total_terlalu_besar() -> AppError {
    AppError::Validasi("Total belanja terlalu besar".to_string())
}

/// Membuat transaksi dari isi keranjang kasir, dalam satu transaksi database.
///
/// Jika satu langkah gagal, fungsi kembali lebih awal lewat `?` dan `tx`
/// di-drop tanpa `commit()`, sehingga semua perubahan dibatalkan (rollback):
/// tidak ada transaksi setengah jadi, dan stok tetap utuh.
pub async fn bayar(
    db: &PgPool,
    kasir_id: i64,
    input: &InputBayar,
    sekarang: DateTime<Utc>,
    zona: Tz,
) -> Result<i64, AppError> {
    let mut tx = db.begin().await?;

    // 1. Ambil dan kunci item keranjang beserta produknya, urut menurut id
    //    produk. Urutan yang sama untuk semua kasir mencegah deadlock. Baris
    //    keranjang ikut dikunci: jika tombol Bayar terkirim dua kali, request
    //    kedua menunggu, lalu mendapati keranjang sudah kosong.
    let daftar = sqlx::query_as::<_, ItemBayar>(
        "SELECT k.produk_id, p.nama, p.harga_jual, p.harga_beli, p.stok, p.aktif, k.jumlah
         FROM keranjang_item k
         JOIN produk p ON p.id = k.produk_id
         WHERE k.pengguna_id = $1
         ORDER BY p.id
         FOR UPDATE",
    )
    .bind(kasir_id)
    .fetch_all(&mut *tx)
    .await?;

    // 2. Validasi, dengan pesan yang menyebut produknya.
    if daftar.is_empty() {
        return Err(AppError::Validasi("Keranjang masih kosong".to_string()));
    }
    for item in &daftar {
        if !item.aktif {
            return Err(AppError::Validasi(format!(
                "{} sudah tidak dijual. Hapus dari keranjang.",
                item.nama
            )));
        }
        if item.stok < item.jumlah {
            return Err(AppError::Konflik(format!(
                "Stok {} tidak cukup (tersisa {})",
                item.nama, item.stok
            )));
        }
    }

    // 3. Hitung subtotal per item, subtotal, total, dan kembalian.
    let mut subtotal_item = Vec::with_capacity(daftar.len());
    let mut subtotal: i64 = 0;
    for item in &daftar {
        let nilai = item
            .harga_jual
            .checked_mul(i64::from(item.jumlah))
            .ok_or_else(total_terlalu_besar)?;
        subtotal = subtotal
            .checked_add(nilai)
            .ok_or_else(total_terlalu_besar)?;
        subtotal_item.push(nilai);
    }
    let bayar = hitung_pembayaran(subtotal, input)?;

    // 4. Ambil id lebih dulu agar nomor transaksi bisa memuat id itu.
    let id: i64 = sqlx::query_scalar("SELECT nextval('transaksi_id_seq')")
        .fetch_one(&mut *tx)
        .await?;
    let nomor = format_nomor(id, waktu::hari_ini(sekarang, zona));
    sqlx::query(
        "INSERT INTO transaksi
             (id, nomor, kasir_id, subtotal, diskon, total, metode_bayar, dibayar, kembalian, dibuat_pada)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(&nomor)
    .bind(kasir_id)
    .bind(bayar.subtotal)
    .bind(bayar.diskon)
    .bind(bayar.total)
    .bind(input.metode_bayar.as_str())
    .bind(bayar.dibayar)
    .bind(bayar.kembalian)
    .bind(sekarang)
    .execute(&mut *tx)
    .await?;

    // 5 dan 6. Simpan item dengan salinan nama dan harga, lalu kurangi stok.
    for (item, nilai) in daftar.iter().zip(subtotal_item) {
        sqlx::query(
            "INSERT INTO transaksi_item
                 (transaksi_id, produk_id, nama_produk, harga_satuan, harga_beli_satuan, jumlah, subtotal)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(item.produk_id)
        .bind(&item.nama)
        .bind(item.harga_jual)
        .bind(item.harga_beli)
        .bind(item.jumlah)
        .bind(nilai)
        .execute(&mut *tx)
        .await?;

        stok::ubah_stok(
            &mut tx,
            item.produk_id,
            -item.jumlah,
            JenisMutasi::Penjualan,
            Some(id),
            kasir_id,
            &nomor,
        )
        .await?;
    }

    // 7. Kosongkan keranjang.
    sqlx::query("DELETE FROM keranjang_item WHERE pengguna_id = $1")
        .bind(kasir_id)
        .execute(&mut *tx)
        .await?;

    // 8. Commit: baru di titik ini semua perubahan terlihat oleh orang lain.
    tx.commit().await?;
    Ok(id)
}

/// Mengambil transaksi yang boleh dilihat `pengguna`.
///
/// Kasir hanya boleh melihat transaksinya sendiri. Transaksi milik orang lain
/// dilaporkan sebagai `TidakDitemukan` (404), bukan `Terlarang` (403), agar
/// keberadaan transaksi itu tidak bocor.
pub async fn ambil(db: &PgPool, id: i64, pengguna: &PenggunaLogin) -> Result<Transaksi, AppError> {
    let transaksi = sqlx::query_as::<_, Transaksi>(
        "SELECT t.*, k.nama AS nama_kasir, b.nama AS nama_pembatal
         FROM transaksi t
         JOIN pengguna k ON k.id = t.kasir_id
         LEFT JOIN pengguna b ON b.id = t.dibatalkan_oleh
         WHERE t.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::TidakDitemukan)?;

    if !pengguna.adalah_pemilik() && transaksi.kasir_id != pengguna.id {
        return Err(AppError::TidakDitemukan);
    }
    Ok(transaksi)
}

/// Item sebuah transaksi, sesuai urutan saat disimpan.
pub async fn item(db: &PgPool, transaksi_id: i64) -> Result<Vec<TransaksiItem>, AppError> {
    let daftar = sqlx::query_as::<_, TransaksiItem>(
        "SELECT id, transaksi_id, produk_id, nama_produk, harga_satuan, harga_beli_satuan, jumlah, subtotal
         FROM transaksi_item
         WHERE transaksi_id = $1
         ORDER BY id",
    )
    .bind(transaksi_id)
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Kriteria riwayat transaksi. Batas waktu dalam UTC; `sampai` eksklusif.
#[derive(Debug, Clone, Default)]
pub struct FilterTransaksi {
    pub dari: Option<DateTime<Utc>>,
    pub sampai: Option<DateTime<Utc>>,
    pub kasir_id: Option<i64>,
    pub status: Option<StatusTransaksi>,
}

/// Riwayat transaksi terbaru lebih dulu, 50 baris per halaman.
///
/// Untuk kasir, filter kasir selalu dipaksa menjadi dirinya sendiri, apa pun
/// isi `filter.kasir_id`. Aturan ini ada di service, bukan hanya di tampilan.
pub async fn daftar(
    db: &PgPool,
    filter: &FilterTransaksi,
    pelihat: &PenggunaLogin,
    hal: i64,
) -> Result<Halaman<Transaksi>, AppError> {
    let kasir_id = if pelihat.adalah_pemilik() {
        filter.kasir_id
    } else {
        Some(pelihat.id)
    };
    let baris = sqlx::query_as::<_, Transaksi>(
        "SELECT t.*, k.nama AS nama_kasir, b.nama AS nama_pembatal
         FROM transaksi t
         JOIN pengguna k ON k.id = t.kasir_id
         LEFT JOIN pengguna b ON b.id = t.dibatalkan_oleh
         WHERE ($1::timestamptz IS NULL OR t.dibuat_pada >= $1)
           AND ($2::timestamptz IS NULL OR t.dibuat_pada < $2)
           AND ($3::bigint IS NULL OR t.kasir_id = $3)
           AND ($4::text IS NULL OR t.status = $4)
         ORDER BY t.dibuat_pada DESC, t.id DESC
         LIMIT $5 OFFSET $6",
    )
    .bind(filter.dari)
    .bind(filter.sampai)
    .bind(kasir_id)
    .bind(filter.status.map(|s| s.as_str()))
    .bind(BARIS_PER_HALAMAN + 1)
    .bind(offset_halaman(hal))
    .fetch_all(db)
    .await?;
    Ok(Halaman::dari_baris(baris, hal))
}

/// Membatalkan transaksi dan mengembalikan stok barangnya (bagian 8.4).
///
/// Hanya pemilik yang boleh membatalkan. Baris transaksi dikunci dengan
/// `FOR UPDATE`, sehingga dua pembatalan bersamaan tidak bisa sama-sama lolos
/// pemeriksaan status; yang kedua mendapat `Konflik` dan stok tidak bertambah lagi.
pub async fn batalkan(
    db: &PgPool,
    id: i64,
    alasan: &str,
    pelaku: &PenggunaLogin,
    sekarang: DateTime<Utc>,
) -> Result<(), AppError> {
    if !pelaku.adalah_pemilik() {
        return Err(AppError::Terlarang);
    }
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err(AppError::Validasi(
            "Alasan pembatalan wajib diisi".to_string(),
        ));
    }

    let mut tx = db.begin().await?;
    let status: String =
        sqlx::query_scalar("SELECT status FROM transaksi WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::TidakDitemukan)?;
    if status != StatusTransaksi::Selesai.as_str() {
        return Err(AppError::Konflik(
            "Transaksi ini sudah dibatalkan".to_string(),
        ));
    }

    sqlx::query(
        "UPDATE transaksi
         SET status = 'batal', alasan_batal = $2, dibatalkan_oleh = $3, dibatalkan_pada = $4
         WHERE id = $1",
    )
    .bind(id)
    .bind(alasan)
    .bind(pelaku.id)
    .bind(sekarang)
    .execute(&mut *tx)
    .await?;

    // Urut menurut produk_id, sama seperti `bayar`, agar tidak deadlock.
    let item: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT produk_id, jumlah FROM transaksi_item WHERE transaksi_id = $1 ORDER BY produk_id, id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    for (produk_id, jumlah) in item {
        stok::ubah_stok(
            &mut tx,
            produk_id,
            jumlah,
            JenisMutasi::Pembatalan,
            Some(id),
            pelaku.id,
            alasan,
        )
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(diskon: i64, metode_bayar: MetodeBayar, dibayar: Option<i64>) -> InputBayar {
        InputBayar {
            diskon,
            metode_bayar,
            dibayar,
        }
    }

    #[test]
    fn tunai_menghitung_kembalian() {
        let hasil = hitung_pembayaran(11_000, &input(1_000, MetodeBayar::Tunai, Some(20_000)));
        assert_eq!(
            hasil.unwrap(),
            Pembayaran {
                subtotal: 11_000,
                diskon: 1_000,
                total: 10_000,
                dibayar: 20_000,
                kembalian: 10_000,
            }
        );
        let pas = hitung_pembayaran(11_000, &input(0, MetodeBayar::Tunai, Some(11_000))).unwrap();
        assert_eq!(pas.kembalian, 0);
    }

    #[test]
    fn tunai_kurang_atau_kosong_ditolak() {
        let kurang = hitung_pembayaran(11_000, &input(0, MetodeBayar::Tunai, Some(10_000)));
        assert!(matches!(kurang, Err(AppError::Validasi(p)) if p == "Uang dibayar kurang Rp1.000"));
        let kosong = hitung_pembayaran(11_000, &input(0, MetodeBayar::Tunai, None));
        assert!(matches!(kosong, Err(AppError::Validasi(_))));
    }

    #[test]
    fn non_tunai_dibayar_sama_dengan_total() {
        for metode in [MetodeBayar::Qris, MetodeBayar::Transfer, MetodeBayar::Debit] {
            // Isian dibayar diabaikan untuk non-tunai.
            let hasil = hitung_pembayaran(11_000, &input(500, metode, Some(50_000))).unwrap();
            assert_eq!(
                (hasil.total, hasil.dibayar, hasil.kembalian),
                (10_500, 10_500, 0)
            );
        }
    }

    #[test]
    fn diskon_harus_di_antara_nol_dan_subtotal() {
        let lebih = hitung_pembayaran(11_000, &input(11_001, MetodeBayar::Qris, None));
        assert!(
            matches!(lebih, Err(AppError::Validasi(p)) if p == "Diskon tidak boleh melebihi subtotal")
        );
        let negatif = hitung_pembayaran(11_000, &input(-1, MetodeBayar::Qris, None));
        assert!(negatif.is_err());
        // Diskon penuh boleh: total 0.
        let penuh = hitung_pembayaran(11_000, &input(11_000, MetodeBayar::Tunai, Some(0))).unwrap();
        assert_eq!(penuh.total, 0);
    }
}
```
<!-- /berkas -->

</details>

**Kasir hanya melihat transaksinya sendiri.** Di `daftar`, filter kasir dipaksa
menjadi kasir itu sendiri, apa pun isi filternya:

```rust
// src/services/transaksi.rs
let kasir_id = if pelihat.adalah_pemilik() {
```

Aturan ini ada di service, bukan hanya di tampilan. Menyembunyikan dropdown
kasir di template tidak cukup, karena siapa pun bisa mengetik parameter URL
sendiri.

**Pembatalan.** `batalkan` mengunci baris transaksi dengan `FOR UPDATE`, lalu
memeriksa statusnya:

```rust
// src/services/transaksi.rs
sqlx::query_scalar("SELECT status FROM transaksi WHERE id = $1 FOR UPDATE")
```

Dua pembatalan bersamaan berjalan bergantian. Yang kedua membaca status `batal`
dan mendapat `Konflik`, sehingga stok tidak dikembalikan dua kali. Setelah status
diubah, setiap item dikembalikan lewat `ubah_stok` dengan jenis
`JenisMutasi::Pembatalan`, jadi riwayat stok tetap lengkap.

Service juga menolak kasir (`AppError::Terlarang`), walaupun rutenya nanti sudah
memakai extractor `Pemilik`. Aturan bisnis tetap berlaku jika service dipanggil
dari tempat lain kelak, misalnya API JSON.

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

## Langkah 3 — Service laporan dan ekspor CSV

**Ganti isi `Cargo.toml`** dengan versi Tahap 6, yang menambahkan crate `csv`:

<!-- berkas: Cargo.toml dari tahap-6 -->
```toml
[package]
name = "kasir-umkm"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1.0.105"
argon2 = "0.6.0"
askama = "0.16.1"
axum = "0.8.9"
axum-extra = { version = "0.12.6", features = ["cookie"] }
chrono = "0.4.45"
chrono-tz = "0.10.4"
csv = "1.4.0"
dotenvy = "0.15.7"
hex = "0.4.3"
rand = "0.10.4"
serde = { version = "1.0.229", features = ["derive"] }
sha2 = "0.11.3"
sqlx = { version = "0.9.1", features = ["runtime-tokio", "tls-rustls", "postgres", "chrono", "migrate", "macros"] }
thiserror = "2.0.21"
tokio = { version = "1.54.1", features = ["full"] }
tower = { version = "0.5.3", features = ["util"] }
tower-http = { version = "0.7.1", features = ["fs", "trace", "set-header", "timeout", "limit"] }
tracing = "0.1.44"
tracing-subscriber = { version = "0.3.23", features = ["env-filter"] }

[dev-dependencies]
http-body-util = "0.1.5"

# Hash password argon2 sengaja berat untuk CPU. Tanpa optimasi (profil dev),
# satu hash bisa makan waktu lebih dari satu detik dan tes jadi lambat.
# Baris di bawah mengoptimasi kedua crate itu saja, juga saat pengembangan.
[profile.dev.package.argon2]
opt-level = 3

[profile.dev.package.blake2]
opt-level = 3
```
<!-- /berkas -->

Salin `Cargo.lock` dari tag `tahap-6`:

```bash
git -C "$REPO" show tahap-6:Cargo.lock > Cargo.lock
```

<!-- salin: Cargo.lock dari tahap-6 -->

**Buat `src/services/laporan.rs`:**

<!-- berkas: src/services/laporan.rs dari tahap-6 -->
```rust
//! Laporan penjualan: ringkasan, per hari, produk terlaris, per kategori,
//! per metode bayar, dan ekspor CSV.
//!
//! Semua angka hanya menghitung transaksi berstatus `selesai`. Periode diisi
//! dalam tanggal lokal toko, lalu dikonversi menjadi batas UTC sebelum
//! dikirim ke SQL. Pengelompokan per hari memakai
//! `(dibuat_pada AT TIME ZONE <zona toko>)::date`.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::laporan::{
    PenjualanHarian, PenjualanKategori, PenjualanMetode, Periode, ProdukTerlaris, RincianKategori,
    RingkasanPenjualan,
};
use crate::models::transaksi::{MetodeBayar, TransaksiItem};
use crate::util::waktu;

fn angka_terlalu_besar() -> AppError {
    AppError::Internal("angka laporan melampaui batas i64".to_string())
}

/// Menghitung rata-rata dan laba kotor dari jumlah mentah.
///
/// Rata-rata dibulatkan ke bawah (pembagian bilangan bulat), dan 0 jika belum
/// ada transaksi, agar tidak terjadi pembagian dengan nol.
pub fn hitung_ringkasan(
    omzet: i64,
    jumlah_transaksi: i64,
    modal: i64,
) -> Option<RingkasanPenjualan> {
    let rata_rata = if jumlah_transaksi == 0 {
        0
    } else {
        omzet.checked_div(jumlah_transaksi)?
    };
    Some(RingkasanPenjualan {
        omzet,
        jumlah_transaksi,
        rata_rata,
        laba_kotor: omzet.checked_sub(modal)?,
    })
}

/// Laba kotor satu transaksi: total − Σ (harga beli satuan × jumlah).
pub fn laba_kotor(total: i64, item: &[TransaksiItem]) -> Option<i64> {
    let mut modal: i64 = 0;
    for i in item {
        let nilai = i.harga_beli_satuan.checked_mul(i64::from(i.jumlah))?;
        modal = modal.checked_add(nilai)?;
    }
    total.checked_sub(modal)
}

/// Omzet, jumlah transaksi, rata-rata, dan laba kotor dalam periode.
pub async fn ringkasan(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<RingkasanPenjualan, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let (jumlah, omzet, modal): (i64, i64, i64) = sqlx::query_as(
        "WITH t AS (
             SELECT id, total FROM transaksi
             WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
         )
         SELECT
             (SELECT COUNT(*) FROM t),
             (SELECT COALESCE(SUM(total), 0)::BIGINT FROM t),
             (SELECT COALESCE(SUM(i.harga_beli_satuan * i.jumlah), 0)::BIGINT
              FROM transaksi_item i JOIN t ON t.id = i.transaksi_id)",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_one(db)
    .await?;
    hitung_ringkasan(omzet, jumlah, modal).ok_or_else(angka_terlalu_besar)
}

/// Penjualan per hari, termasuk hari tanpa transaksi (bernilai 0).
pub async fn per_hari(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<Vec<PenjualanHarian>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let baris: Vec<(NaiveDate, i64, i64, i64)> = sqlx::query_as(
        "WITH t AS (
             SELECT id, total, (dibuat_pada AT TIME ZONE $3)::date AS tanggal
             FROM transaksi
             WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
         ),
         modal AS (
             SELECT i.transaksi_id, SUM(i.harga_beli_satuan * i.jumlah) AS modal
             FROM transaksi_item i JOIN t ON t.id = i.transaksi_id
             GROUP BY i.transaksi_id
         )
         SELECT t.tanggal, COUNT(*), SUM(t.total)::BIGINT, COALESCE(SUM(modal.modal), 0)::BIGINT
         FROM t LEFT JOIN modal ON modal.transaksi_id = t.id
         GROUP BY t.tanggal",
    )
    .bind(awal)
    .bind(akhir)
    .bind(zona.name())
    .fetch_all(db)
    .await?;

    // SQL hanya mengembalikan hari yang ada transaksinya. BTreeMap menyimpan
    // hasilnya menurut tanggal, lalu setiap tanggal periode dicari di sana.
    let menurut_tanggal: BTreeMap<NaiveDate, (i64, i64, i64)> = baris
        .into_iter()
        .map(|(tanggal, jumlah, omzet, modal)| (tanggal, (jumlah, omzet, modal)))
        .collect();

    periode
        .semua_tanggal()
        .map(|tanggal| {
            let (jumlah, omzet, modal) = menurut_tanggal.get(&tanggal).copied().unwrap_or_default();
            Ok(PenjualanHarian {
                tanggal,
                omzet,
                jumlah_transaksi: jumlah,
                laba_kotor: omzet.checked_sub(modal).ok_or_else(angka_terlalu_besar)?,
            })
        })
        .collect()
}

/// Produk terlaris menurut jumlah terjual, beserta nilai penjualannya.
pub async fn produk_terlaris(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
    batas: i64,
) -> Result<Vec<ProdukTerlaris>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let daftar = sqlx::query_as::<_, ProdukTerlaris>(
        "SELECT i.produk_id, p.nama, SUM(i.jumlah)::BIGINT AS jumlah, SUM(i.subtotal)::BIGINT AS nilai
         FROM transaksi_item i
         JOIN transaksi t ON t.id = i.transaksi_id
         JOIN produk p ON p.id = i.produk_id
         WHERE t.status = 'selesai' AND t.dibuat_pada >= $1 AND t.dibuat_pada < $2
         GROUP BY i.produk_id, p.nama
         ORDER BY jumlah DESC, nilai DESC, p.nama
         LIMIT $3",
    )
    .bind(awal)
    .bind(akhir)
    .bind(batas)
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Nilai penjualan per kategori (subtotal item sebelum diskon, kategori saat ini),
/// ditambah total diskon sebagai baris terpisah.
pub async fn per_kategori(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<RincianKategori, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let baris = sqlx::query_as::<_, PenjualanKategori>(
        "SELECT COALESCE(k.nama, 'Tanpa kategori') AS nama_kategori, SUM(i.subtotal)::BIGINT AS nilai
         FROM transaksi_item i
         JOIN transaksi t ON t.id = i.transaksi_id
         JOIN produk p ON p.id = i.produk_id
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE t.status = 'selesai' AND t.dibuat_pada >= $1 AND t.dibuat_pada < $2
         GROUP BY k.id, k.nama
         ORDER BY nilai DESC, nama_kategori",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_all(db)
    .await?;

    let diskon: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(diskon), 0)::BIGINT FROM transaksi
         WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_one(db)
    .await?;

    // Agregasi di Rust dengan iterator: try_fold berhenti di overflow pertama.
    let total = baris
        .iter()
        .try_fold(0_i64, |jumlah, b| jumlah.checked_add(b.nilai))
        .and_then(|jumlah| jumlah.checked_sub(diskon))
        .ok_or_else(angka_terlalu_besar)?;

    Ok(RincianKategori {
        baris,
        diskon,
        total,
    })
}

/// Penjualan per metode bayar, memakai `transaksi.total`.
pub async fn per_metode(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<Vec<PenjualanMetode>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let daftar = sqlx::query_as::<_, PenjualanMetode>(
        "SELECT metode_bayar, COUNT(*) AS jumlah_transaksi, SUM(total)::BIGINT AS nilai
         FROM transaksi
         WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
         GROUP BY metode_bayar
         ORDER BY nilai DESC, metode_bayar",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Satu baris ekspor CSV (satu transaksi).
#[derive(Debug, sqlx::FromRow)]
struct BarisCsv {
    dibuat_pada: DateTime<Utc>,
    nomor: String,
    nama_kasir: String,
    #[sqlx(try_from = "String")]
    metode_bayar: MetodeBayar,
    subtotal: i64,
    diskon: i64,
    total: i64,
    modal: i64,
}

/// Isi file CSV penjualan: satu baris per transaksi selesai.
///
/// Pemisahnya `;` karena Excel berbahasa Indonesia memakai koma sebagai pemisah
/// desimal. File diawali BOM UTF-8 agar Excel membaca huruf non-ASCII dengan benar.
pub async fn csv_penjualan(db: &PgPool, periode: &Periode, zona: Tz) -> Result<Vec<u8>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let baris = sqlx::query_as::<_, BarisCsv>(
        "SELECT t.dibuat_pada, t.nomor, k.nama AS nama_kasir, t.metode_bayar,
                t.subtotal, t.diskon, t.total,
                COALESCE((SELECT SUM(i.harga_beli_satuan * i.jumlah)
                          FROM transaksi_item i WHERE i.transaksi_id = t.id), 0)::BIGINT AS modal
         FROM transaksi t
         JOIN pengguna k ON k.id = t.kasir_id
         WHERE t.status = 'selesai' AND t.dibuat_pada >= $1 AND t.dibuat_pada < $2
         ORDER BY t.dibuat_pada, t.id",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_all(db)
    .await?;

    const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
    let mut penulis = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(BOM.to_vec());
    let gagal_tulis = |e: csv::Error| AppError::Internal(format!("gagal menulis CSV: {e}"));

    penulis
        .write_record([
            "Tanggal",
            "Nomor",
            "Kasir",
            "Metode",
            "Subtotal",
            "Diskon",
            "Total",
            "Laba kotor",
        ])
        .map_err(gagal_tulis)?;
    for b in baris {
        let laba = b
            .total
            .checked_sub(b.modal)
            .ok_or_else(angka_terlalu_besar)?;
        let tanggal = waktu::format_tanggal(&waktu::ke_zona_toko(b.dibuat_pada, zona));
        penulis
            .write_record([
                tanggal,
                b.nomor,
                b.nama_kasir,
                b.metode_bayar.to_string(),
                b.subtotal.to_string(),
                b.diskon.to_string(),
                b.total.to_string(),
                laba.to_string(),
            ])
            .map_err(gagal_tulis)?;
    }
    penulis
        .into_inner()
        .map_err(|e| AppError::Internal(format!("gagal menyelesaikan CSV: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rata_rata_dibulatkan_ke_bawah_dan_nol_tanpa_transaksi() {
        let r = hitung_ringkasan(49_000, 3, 40_000).unwrap();
        assert_eq!(r.rata_rata, 16_333);
        assert_eq!(r.laba_kotor, 9_000);
        let kosong = hitung_ringkasan(0, 0, 0).unwrap();
        assert_eq!(kosong, RingkasanPenjualan::default());
    }

    #[test]
    fn laba_kotor_per_transaksi() {
        let item = |harga_beli_satuan, jumlah| TransaksiItem {
            id: 0,
            transaksi_id: 0,
            produk_id: 0,
            nama_produk: String::new(),
            harga_satuan: 1,
            harga_beli_satuan,
            jumlah,
            subtotal: 0,
        };
        assert_eq!(
            laba_kotor(15_000, &[item(8_000, 1), item(4_000, 1)]),
            Some(3_000)
        );
        assert_eq!(laba_kotor(i64::MIN, &[item(1, 1)]), None);
    }
}
```
<!-- /berkas -->

**Ringkasan: SQL menjumlahkan, Rust menghitung sisanya.** Fungsi `ringkasan`
mengambil jumlah transaksi, omzet, dan modal dalam satu query. Dua detail SQL:

- `SUM` atas `BIGINT` di PostgreSQL menghasilkan `NUMERIC`, jadi di-*cast*
  `::BIGINT` agar cocok dengan `i64`.
- `COALESCE(..., 0)` karena `SUM` atas nol baris menghasilkan `NULL`.

Rata-rata dan laba kotor dihitung di fungsi murni `hitung_ringkasan`, yang dites
tanpa database. Pembagian bilangan bulat di Rust membuang sisa (49.000 ÷ 3 =
16.333), sesuai aturan "dibulatkan ke bawah".

**Per hari: zona waktu di SQL, hari kosong di Rust.** `per_hari` mengelompokkan
transaksi menurut tanggal lokal toko:

```rust
// src/services/laporan.rs
SELECT id, total, (dibuat_pada AT TIME ZONE $3)::date AS tanggal
```

Parameter `$3` diisi `zona.name()`, yaitu teks seperti `"Asia/Jakarta"`.
`AT TIME ZONE` mengubah `TIMESTAMPTZ` menjadi jam dinding WIB, lalu `::date`
mengambil tanggalnya. Transaksi pukul 17.30 UTC tanggal 3 menjadi 00.30 WIB
tanggal 4.

SQL hanya mengembalikan hari yang ada transaksinya, padahal grafik butuh semua
hari. Hasil SQL dimasukkan ke `BTreeMap<NaiveDate, ...>`, lalu setiap tanggal di
periode dicari di map itu:

- `menurut_tanggal.get(&tanggal).copied().unwrap_or_default()`: jika tanggal
  tidak ada, hasilnya `(0, 0, 0)`, tanpa panic.
- `HashMap` juga bisa dipakai di sini. `BTreeMap` dipilih karena isinya terurut
  menurut tanggal, sehingga mudah diperiksa saat debugging.
- Closure di `map` mengembalikan `Result`, dan `.collect()` ke
  `Result<Vec<_>, AppError>` berhenti di error pertama. Ini cara iterator
  menangani kegagalan.

**Per kategori: menjumlahkan dengan iterator.**

```rust
// src/services/laporan.rs
.try_fold(0_i64, |jumlah, b| jumlah.checked_add(b.nilai))
```

`try_fold` seperti `sum()`, tetapi berhenti jika closure mengembalikan `None`.
Kategori memakai subtotal item **sebelum** diskon, jadi diskon tampil sebagai
baris tersendiri, dan jumlah semua kategori dikurangi diskon sama dengan omzet.

Kapan SQL, kapan iterator? SQL unggul untuk data besar, karena hanya hasilnya
yang dikirim ke aplikasi. Iterator unggul untuk perhitungan kecil atas data yang
sudah ada di memori, karena mudah dites tanpa database.

**CSV untuk Excel berbahasa Indonesia.** `csv_penjualan` menulis CSV ke memori:

```rust
// src/services/laporan.rs
const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
let mut penulis = csv::WriterBuilder::new()
    .delimiter(b';')
    .from_writer(BOM.to_vec());
```

- Excel berbahasa Indonesia memakai koma sebagai pemisah desimal, jadi kolom
  dipisah `;`.
- File diawali BOM (tiga byte penanda UTF-8). Tanpa BOM, Excel menebak encoding
  dan huruf seperti "é" bisa rusak.
- `from_writer` menerima apa pun yang mengimplementasikan trait
  `std::io::Write`. `Vec<u8>` adalah salah satunya, jadi CSV ditulis ke memori
  lalu dikirim sebagai respons.

**Ganti isi `src/services/mod.rs`:** tambahkan `pub mod laporan;`.

<!-- beda: src/services/mod.rs tahap-5..tahap-6 -->
```diff
@@ -7,6 +7,7 @@ use sqlx::PgPool;
 
 pub mod auth;
 pub mod keranjang;
+pub mod laporan;
 pub mod pengaturan;
 pub mod pengguna;
 pub mod produk;
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/services/mod.rs dari tahap-6 -->
```rust
//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod auth;
pub mod keranjang;
pub mod laporan;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;
pub mod transaksi;

/// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(db).await?;
    Ok(())
}

/// `true` jika error berasal dari pelanggaran constraint `UNIQUE`.
///
/// Validasi di Rust adalah lapisan utama; constraint database adalah pengaman
/// terakhir. Pelanggaran `UNIQUE` diterjemahkan menjadi pesan ramah oleh
/// service yang memanggil fungsi ini.
pub fn adalah_pelanggaran_unik(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|e| e.is_unique_violation())
}

/// `true` jika error berasal dari pelanggaran foreign key, misalnya kategori
/// yang dipilih ternyata sudah dihapus.
pub fn adalah_pelanggaran_fk(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|e| e.is_foreign_key_violation())
}
```
<!-- /berkas -->

</details>

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `39 passed`: dua tes `hitung_ringkasan` dan `laba_kotor`.

## Langkah 4 — Riwayat dan detail transaksi

**Buat `templates/transaksi/daftar.html`** dan **`templates/transaksi/detail.html`:**

<!-- berkas: templates/transaksi/daftar.html dari tahap-6 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Riwayat transaksi</h1>
  <p>{% if adalah_pemilik %}Semua transaksi, terbaru lebih dulu.{% else %}Transaksi yang Anda layani, terbaru lebih dulu.{% endif %}</p>
</hgroup>
<form method="get" action="/transaksi" class="filter">
  <div>
    <label for="dari">Dari tanggal</label>
    <input type="date" id="dari" name="dari" value="{{ dari }}">
  </div>
  <div>
    <label for="sampai">Sampai tanggal</label>
    <input type="date" id="sampai" name="sampai" value="{{ sampai }}">
  </div>
  {% if adalah_pemilik %}
  <div>
    <label for="kasir">Kasir</label>
    <select id="kasir" name="kasir">
      <option value="">Semua kasir</option>
      {% for k in pilihan_kasir %}
      <option value="{{ k.id }}" {% if kasir == k.id.to_string() %}selected{% endif %}>{{ k.nama }}</option>
      {% endfor %}
    </select>
  </div>
  {% endif %}
  <div>
    <label for="status">Status</label>
    <select id="status" name="status">
      <option value="">Semua status</option>
      {% for s in pilihan_status %}
      <option value="{{ s.as_str() }}" {% if status == s.as_str() %}selected{% endif %}>{{ s }}</option>
      {% endfor %}
    </select>
  </div>
  <div><button type="submit" class="secondary">Terapkan</button></div>
</form>
{% if transaksi.is_empty() %}
<p>Belum ada transaksi yang cocok.</p>
{% else %}
<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr>
      <th>Waktu</th><th>Nomor</th>{% if adalah_pemilik %}<th>Kasir</th>{% endif %}
      <th>Metode</th><th class="angka">Total</th><th>Status</th>
    </tr>
  </thead>
  <tbody>
    {% for baris in transaksi %}
    <tr>
      <td>{{ baris.waktu|tanggal }}</td>
      <td><a href="/transaksi/{{ baris.t.id }}">{{ baris.t.nomor }}</a></td>
      {% if adalah_pemilik %}<td>{{ baris.t.nama_kasir }}</td>{% endif %}
      <td>{{ baris.t.metode_bayar }}</td>
      <td class="angka">{{ baris.t.total|rupiah }}</td>
      <td><span class="badge badge-{{ baris.t.status.as_str() }}">{{ baris.t.status }}</span></td>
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

<!-- berkas: templates/transaksi/detail.html dari tahap-6 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>{{ t.nomor }}
    {% if t.batal() %}<span class="badge badge-batal">DIBATALKAN</span>{% else %}<span class="badge badge-selesai">Selesai</span>{% endif %}
  </h1>
  <p>{{ waktu|tanggal }} · Kasir: {{ t.nama_kasir }} · {{ t.metode_bayar }}</p>
</hgroup>

<div class="aksi-baris">
  <a href="/transaksi/{{ t.id }}/struk" role="button" class="outline">Lihat struk</a>
  <a href="/transaksi" role="button" class="secondary outline">Kembali ke riwayat</a>
</div>

{% if t.batal() %}
<article class="pesan pesan-gagal">
  <strong>Transaksi ini DIBATALKAN</strong> dan stoknya sudah dikembalikan.<br>
  Alasan: {% if let Some(alasan) = t.alasan_batal %}{{ alasan }}{% endif %}<br>
  Oleh: {% if let Some(nama) = t.nama_pembatal %}{{ nama }}{% endif %}
  {% if let Some(w) = waktu_batal %} · {{ (*w)|tanggal }}{% endif %}
</article>
{% endif %}

<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr><th>Produk</th><th class="angka">Jumlah</th><th class="angka">Harga</th><th class="angka">Subtotal</th></tr>
  </thead>
  <tbody>
    {% for i in item %}
    <tr>
      <td>{{ i.nama_produk }}</td>
      <td class="angka">{{ i.jumlah }}</td>
      <td class="angka">{{ i.harga_satuan|rupiah }}</td>
      <td class="angka">{{ i.subtotal|rupiah }}</td>
    </tr>
    {% endfor %}
  </tbody>
  <tfoot>
    <tr><td colspan="3">Subtotal</td><td class="angka">{{ t.subtotal|rupiah }}</td></tr>
    {% if t.diskon > 0 %}<tr><td colspan="3">Diskon</td><td class="angka">-{{ t.diskon|rupiah }}</td></tr>{% endif %}
    <tr><th colspan="3">Total</th><th class="angka">{{ t.total|rupiah }}</th></tr>
    <tr><td colspan="3">Dibayar ({{ t.metode_bayar }})</td><td class="angka">{{ t.dibayar|rupiah }}</td></tr>
    {% if t.tunai() %}<tr><td colspan="3">Kembalian</td><td class="angka">{{ t.kembalian|rupiah }}</td></tr>{% endif %}
    {% if let Some(laba) = laba_kotor %}<tr><td colspan="3">Laba kotor</td><td class="angka">{{ (*laba)|rupiah }}</td></tr>{% endif %}
  </tfoot>
</table>
</div>

{% if adalah_pemilik && !t.batal() %}
<article class="form-sedang">
  <header><strong>Batalkan transaksi</strong></header>
  <p><small>Stok semua barang di transaksi ini akan dikembalikan. Pembatalan tidak bisa diurungkan.</small></p>
  <form method="post" action="/transaksi/{{ t.id }}/batal"
        hx-post="/transaksi/{{ t.id }}/batal"
        hx-confirm="Batalkan transaksi {{ t.nomor }}? Stok barangnya akan dikembalikan.">
    <label for="alasan">Alasan pembatalan</label>
    <input type="text" id="alasan" name="alasan" maxlength="200" required placeholder="Misalnya salah input jumlah">
    <button type="submit" class="secondary">Batalkan transaksi</button>
  </form>
</article>
{% endif %}
{% endblock %}
```
<!-- /berkas -->

Tombol Batalkan di halaman detail adalah form POST dengan isian alasan. Tombol
itu hanya tampil untuk pemilik dan transaksi berstatus selesai.

**Ganti isi `src/routes/transaksi.rs`:**

<!-- beda: src/routes/transaksi.rs tahap-5..tahap-6 -->
```diff
@@ -1,19 +1,214 @@
-//! Struk transaksi (Tahap 5); riwayat, detail, dan pembatalan menyusul di Tahap 6.
+//! Riwayat, detail, struk, dan pembatalan transaksi.
+//!
+//! Kasir hanya bisa membuka transaksinya sendiri. Aturan itu diperiksa di
+//! `services::transaksi` (`daftar` dan `ambil`), jadi handler di sini cukup
+//! meneruskan pengguna yang login.
 
 use askama::Template;
-use axum::extract::{Path, State};
-use axum::response::IntoResponse;
-use chrono::DateTime;
+use axum::Form;
+use axum::extract::{Path, Query, State};
+use axum::http::HeaderMap;
+use axum::response::{IntoResponse, Response};
+use chrono::{DateTime, Utc};
 use chrono_tz::Tz;
+use serde::Deserialize;
 
+use crate::auth::Pemilik;
 use crate::error::AppError;
 use crate::models::pengaturan::PengaturanToko;
-use crate::models::pengguna::PenggunaLogin;
-use crate::models::transaksi::{Transaksi, TransaksiItem};
+use crate::models::pengguna::{Pengguna, PenggunaLogin};
+use crate::models::transaksi::{StatusTransaksi, Transaksi, TransaksiItem};
 use crate::services;
+use crate::services::transaksi::FilterTransaksi;
 use crate::state::AppState;
-use crate::util::waktu;
-use crate::views::{filters, render};
+use crate::util::{validasi, waktu};
+use crate::views::{Layout, Paginasi, ParamPesan, arahkan, filters, nomor_halaman, render};
+
+// ---------------------------------------------------------------------------
+// Riwayat
+// ---------------------------------------------------------------------------
+
+#[derive(Debug, Default, Deserialize)]
+pub struct ParamTransaksi {
+    dari: Option<String>,
+    sampai: Option<String>,
+    kasir: Option<String>,
+    status: Option<String>,
+    hal: Option<String>,
+}
+
+/// Transaksi dengan waktu yang sudah dikonversi ke zona toko.
+pub struct TransaksiTampil {
+    t: Transaksi,
+    waktu: DateTime<Tz>,
+}
+
+#[derive(Template)]
+#[template(path = "transaksi/daftar.html")]
+struct HalamanDaftarTransaksi {
+    layout: Layout,
+    dari: String,
+    sampai: String,
+    kasir: String,
+    status: String,
+    /// Pilihan filter kasir; hanya diisi untuk pemilik.
+    pilihan_kasir: Vec<Pengguna>,
+    pilihan_status: [StatusTransaksi; 2],
+    transaksi: Vec<TransaksiTampil>,
+    paginasi: Paginasi,
+    adalah_pemilik: bool,
+}
+
+/// `GET /transaksi?dari=&sampai=&kasir=&status=&hal=`
+pub async fn daftar(
+    State(state): State<AppState>,
+    pengguna: PenggunaLogin,
+    Query(param): Query<ParamTransaksi>,
+) -> Result<impl IntoResponse, AppError> {
+    let zona = state.config.zona_waktu;
+    let dari = param.dari.as_deref().and_then(waktu::parse_tanggal);
+    let sampai = param.sampai.as_deref().and_then(waktu::parse_tanggal);
+    let kasir_id = param.kasir.as_deref().and_then(|t| t.parse::<i64>().ok());
+    let status = param
+        .status
+        .as_deref()
+        .and_then(|t| t.parse::<StatusTransaksi>().ok());
+
+    let filter = FilterTransaksi {
+        dari: dari.map(|d| waktu::awal_hari_utc(d, zona)),
+        sampai: sampai.map(|s| waktu::rentang_utc(s, s, zona).1),
+        kasir_id,
+        status,
+    };
+    let hal = nomor_halaman(param.hal.as_deref());
+    let hasil = services::transaksi::daftar(&state.db, &filter, &pengguna, hal).await?;
+
+    let adalah_pemilik = pengguna.adalah_pemilik();
+    let pilihan_kasir = if adalah_pemilik {
+        services::pengguna::daftar(&state.db).await?
+    } else {
+        Vec::new()
+    };
+
+    let isian_dari = dari.map(|d| d.to_string()).unwrap_or_default();
+    let isian_sampai = sampai.map(|s| s.to_string()).unwrap_or_default();
+    // Kasir tidak bisa memilih kasir lain, jadi filter itu tidak dibawa ke tautan.
+    let isian_kasir = kasir_id
+        .filter(|_| adalah_pemilik)
+        .map(|id| id.to_string())
+        .unwrap_or_default();
+    let isian_status = status.map(|s| s.as_str().to_string()).unwrap_or_default();
+    let paginasi = Paginasi::baru(
+        "/transaksi",
+        &[
+            ("dari", &isian_dari),
+            ("sampai", &isian_sampai),
+            ("kasir", &isian_kasir),
+            ("status", &isian_status),
+        ],
+        hasil.hal,
+        hasil.ada_berikutnya,
+    );
+
+    let transaksi = hasil
+        .isi
+        .into_iter()
+        .map(|t| TransaksiTampil {
+            waktu: waktu::ke_zona_toko(t.dibuat_pada, zona),
+            t,
+        })
+        .collect();
+
+    render(&HalamanDaftarTransaksi {
+        layout: Layout::baru("Riwayat transaksi", "transaksi", &pengguna),
+        dari: isian_dari,
+        sampai: isian_sampai,
+        kasir: isian_kasir,
+        status: isian_status,
+        pilihan_kasir,
+        pilihan_status: StatusTransaksi::SEMUA,
+        transaksi,
+        paginasi,
+        adalah_pemilik,
+    })
+}
+
+// ---------------------------------------------------------------------------
+// Detail dan pembatalan
+// ---------------------------------------------------------------------------
+
+#[derive(Template)]
+#[template(path = "transaksi/detail.html")]
+struct HalamanDetailTransaksi {
+    layout: Layout,
+    t: Transaksi,
+    item: Vec<TransaksiItem>,
+    waktu: DateTime<Tz>,
+    waktu_batal: Option<DateTime<Tz>>,
+    adalah_pemilik: bool,
+    /// Laba kotor transaksi; hanya untuk pemilik (kasir tidak melihat harga modal).
+    laba_kotor: Option<i64>,
+}
+
+/// `GET /transaksi/{id}`
+pub async fn detail(
+    State(state): State<AppState>,
+    pengguna: PenggunaLogin,
+    Path(id): Path<i64>,
+    Query(param): Query<ParamPesan>,
+) -> Result<impl IntoResponse, AppError> {
+    let zona = state.config.zona_waktu;
+    let t = services::transaksi::ambil(&state.db, id, &pengguna).await?;
+    let item = services::transaksi::item(&state.db, id).await?;
+    let adalah_pemilik = pengguna.adalah_pemilik();
+    let laba_kotor = if adalah_pemilik {
+        services::laporan::laba_kotor(t.total, &item)
+    } else {
+        None
+    };
+
+    render(&HalamanDetailTransaksi {
+        layout: Layout::baru(format!("Transaksi {}", t.nomor), "transaksi", &pengguna)
+            .dengan_pesan(param.pesan.as_deref()),
+        waktu: waktu::ke_zona_toko(t.dibuat_pada, zona),
+        waktu_batal: t.dibatalkan_pada.map(|w| waktu::ke_zona_toko(w, zona)),
+        t,
+        item,
+        adalah_pemilik,
+        laba_kotor,
+    })
+}
+
+#[derive(Debug, Default, Deserialize)]
+#[serde(default)]
+pub struct BatalForm {
+    alasan: String,
+}
+
+/// `POST /transaksi/{id}/batal`
+///
+/// Alasan kosong atau transaksi yang sudah batal menghasilkan `Validasi` atau
+/// `Konflik`. Untuk request htmx, middleware error menampilkannya di
+/// `#pesan-htmx` dengan status 200; untuk form biasa, sebagai halaman 422.
+pub async fn batal(
+    State(state): State<AppState>,
+    Pemilik(pemilik): Pemilik,
+    Path(id): Path<i64>,
+    headers: HeaderMap,
+    Form(form): Form<BatalForm>,
+) -> Result<Response, AppError> {
+    let alasan = validasi::teks_wajib(&form.alasan, 200)
+        .map_err(|p| AppError::Validasi(format!("Alasan pembatalan: {p}")))?;
+    services::transaksi::batalkan(&state.db, id, &alasan, &pemilik, Utc::now()).await?;
+    Ok(arahkan(
+        &headers,
+        &format!("/transaksi/{id}?pesan=transaksi-dibatalkan"),
+    ))
+}
+
+// ---------------------------------------------------------------------------
+// Struk
+// ---------------------------------------------------------------------------
 
 #[derive(Template)]
 #[template(path = "transaksi/struk.html")]
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/transaksi.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/transaksi.rs dari tahap-6 -->
```rust
//! Riwayat, detail, struk, dan pembatalan transaksi.
//!
//! Kasir hanya bisa membuka transaksinya sendiri. Aturan itu diperiksa di
//! `services::transaksi` (`daftar` dan `ambil`), jadi handler di sini cukup
//! meneruskan pengguna yang login.

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;
use crate::models::pengguna::{Pengguna, PenggunaLogin};
use crate::models::transaksi::{StatusTransaksi, Transaksi, TransaksiItem};
use crate::services;
use crate::services::transaksi::FilterTransaksi;
use crate::state::AppState;
use crate::util::{validasi, waktu};
use crate::views::{Layout, Paginasi, ParamPesan, arahkan, filters, nomor_halaman, render};

// ---------------------------------------------------------------------------
// Riwayat
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
pub struct ParamTransaksi {
    dari: Option<String>,
    sampai: Option<String>,
    kasir: Option<String>,
    status: Option<String>,
    hal: Option<String>,
}

/// Transaksi dengan waktu yang sudah dikonversi ke zona toko.
pub struct TransaksiTampil {
    t: Transaksi,
    waktu: DateTime<Tz>,
}

#[derive(Template)]
#[template(path = "transaksi/daftar.html")]
struct HalamanDaftarTransaksi {
    layout: Layout,
    dari: String,
    sampai: String,
    kasir: String,
    status: String,
    /// Pilihan filter kasir; hanya diisi untuk pemilik.
    pilihan_kasir: Vec<Pengguna>,
    pilihan_status: [StatusTransaksi; 2],
    transaksi: Vec<TransaksiTampil>,
    paginasi: Paginasi,
    adalah_pemilik: bool,
}

/// `GET /transaksi?dari=&sampai=&kasir=&status=&hal=`
pub async fn daftar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Query(param): Query<ParamTransaksi>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let dari = param.dari.as_deref().and_then(waktu::parse_tanggal);
    let sampai = param.sampai.as_deref().and_then(waktu::parse_tanggal);
    let kasir_id = param.kasir.as_deref().and_then(|t| t.parse::<i64>().ok());
    let status = param
        .status
        .as_deref()
        .and_then(|t| t.parse::<StatusTransaksi>().ok());

    let filter = FilterTransaksi {
        dari: dari.map(|d| waktu::awal_hari_utc(d, zona)),
        sampai: sampai.map(|s| waktu::rentang_utc(s, s, zona).1),
        kasir_id,
        status,
    };
    let hal = nomor_halaman(param.hal.as_deref());
    let hasil = services::transaksi::daftar(&state.db, &filter, &pengguna, hal).await?;

    let adalah_pemilik = pengguna.adalah_pemilik();
    let pilihan_kasir = if adalah_pemilik {
        services::pengguna::daftar(&state.db).await?
    } else {
        Vec::new()
    };

    let isian_dari = dari.map(|d| d.to_string()).unwrap_or_default();
    let isian_sampai = sampai.map(|s| s.to_string()).unwrap_or_default();
    // Kasir tidak bisa memilih kasir lain, jadi filter itu tidak dibawa ke tautan.
    let isian_kasir = kasir_id
        .filter(|_| adalah_pemilik)
        .map(|id| id.to_string())
        .unwrap_or_default();
    let isian_status = status.map(|s| s.as_str().to_string()).unwrap_or_default();
    let paginasi = Paginasi::baru(
        "/transaksi",
        &[
            ("dari", &isian_dari),
            ("sampai", &isian_sampai),
            ("kasir", &isian_kasir),
            ("status", &isian_status),
        ],
        hasil.hal,
        hasil.ada_berikutnya,
    );

    let transaksi = hasil
        .isi
        .into_iter()
        .map(|t| TransaksiTampil {
            waktu: waktu::ke_zona_toko(t.dibuat_pada, zona),
            t,
        })
        .collect();

    render(&HalamanDaftarTransaksi {
        layout: Layout::baru("Riwayat transaksi", "transaksi", &pengguna),
        dari: isian_dari,
        sampai: isian_sampai,
        kasir: isian_kasir,
        status: isian_status,
        pilihan_kasir,
        pilihan_status: StatusTransaksi::SEMUA,
        transaksi,
        paginasi,
        adalah_pemilik,
    })
}

// ---------------------------------------------------------------------------
// Detail dan pembatalan
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "transaksi/detail.html")]
struct HalamanDetailTransaksi {
    layout: Layout,
    t: Transaksi,
    item: Vec<TransaksiItem>,
    waktu: DateTime<Tz>,
    waktu_batal: Option<DateTime<Tz>>,
    adalah_pemilik: bool,
    /// Laba kotor transaksi; hanya untuk pemilik (kasir tidak melihat harga modal).
    laba_kotor: Option<i64>,
}

/// `GET /transaksi/{id}`
pub async fn detail(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Path(id): Path<i64>,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let t = services::transaksi::ambil(&state.db, id, &pengguna).await?;
    let item = services::transaksi::item(&state.db, id).await?;
    let adalah_pemilik = pengguna.adalah_pemilik();
    let laba_kotor = if adalah_pemilik {
        services::laporan::laba_kotor(t.total, &item)
    } else {
        None
    };

    render(&HalamanDetailTransaksi {
        layout: Layout::baru(format!("Transaksi {}", t.nomor), "transaksi", &pengguna)
            .dengan_pesan(param.pesan.as_deref()),
        waktu: waktu::ke_zona_toko(t.dibuat_pada, zona),
        waktu_batal: t.dibatalkan_pada.map(|w| waktu::ke_zona_toko(w, zona)),
        t,
        item,
        adalah_pemilik,
        laba_kotor,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BatalForm {
    alasan: String,
}

/// `POST /transaksi/{id}/batal`
///
/// Alasan kosong atau transaksi yang sudah batal menghasilkan `Validasi` atau
/// `Konflik`. Untuk request htmx, middleware error menampilkannya di
/// `#pesan-htmx` dengan status 200; untuk form biasa, sebagai halaman 422.
pub async fn batal(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<BatalForm>,
) -> Result<Response, AppError> {
    let alasan = validasi::teks_wajib(&form.alasan, 200)
        .map_err(|p| AppError::Validasi(format!("Alasan pembatalan: {p}")))?;
    services::transaksi::batalkan(&state.db, id, &alasan, &pemilik, Utc::now()).await?;
    Ok(arahkan(
        &headers,
        &format!("/transaksi/{id}?pesan=transaksi-dibatalkan"),
    ))
}

// ---------------------------------------------------------------------------
// Struk
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "transaksi/struk.html")]
struct HalamanStruk {
    toko: PengaturanToko,
    t: Transaksi,
    item: Vec<TransaksiItem>,
    waktu: DateTime<Tz>,
}

/// `GET /transaksi/{id}/struk`: struk siap cetak.
pub async fn struk(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    // `ambil` sudah memeriksa bahwa kasir hanya membuka transaksinya sendiri.
    let t = services::transaksi::ambil(&state.db, id, &pengguna).await?;
    let item = services::transaksi::item(&state.db, id).await?;
    let toko = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanStruk {
        waktu: waktu::ke_zona_toko(t.dibuat_pada, state.config.zona_waktu),
        toko,
        t,
        item,
    })
}
```
<!-- /berkas -->

</details>

Handler di file ini tipis: membaca filter dari URL, meneruskan pengguna yang
login ke service, lalu merender hasilnya. Aturan "kasir hanya melihat miliknya
sendiri" sepenuhnya ada di service.

## Langkah 5 — Dasbor

**Ganti isi `templates/dasbor/index.html`:**

<!-- berkas: templates/dasbor/index.html dari tahap-6 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Dasbor</h1>
  <p>{{ nama_toko }} · hari ini {{ tanggal }}</p>
</hgroup>

<section class="kartu-angka" aria-label="Penjualan hari ini">
  <article><small>Omzet hari ini</small><div class="nilai">{{ hari_ini.omzet|rupiah }}</div></article>
  <article><small>Jumlah transaksi</small><div class="nilai">{{ hari_ini.jumlah_transaksi }}</div></article>
  <article><small>Rata-rata per transaksi</small><div class="nilai">{{ hari_ini.rata_rata|rupiah }}</div></article>
  <article><small>Laba kotor</small><div class="nilai">{{ hari_ini.laba_kotor|rupiah }}</div></article>
</section>

<div class="grid">
  <section>
    <h2>Omzet 7 hari terakhir</h2>
    <div class="grafik-batang">
      {% for b in tren %}
      <div class="batang-baris">
        <span>{{ b.label }}</span>
        {#- Lebar batang dihitung di Rust (persen terhadap omzet tertinggi). -#}
        <div class="batang-wadah"><div class="batang" style="width: {{ b.persen }}%"></div></div>
        <span class="angka">{{ b.omzet|rupiah }}</span>
      </div>
      {% endfor %}
    </div>
    <p><a href="/laporan/penjualan">Lihat laporan lengkap</a></p>
  </section>

  <section>
    <h2>Produk terlaris 7 hari</h2>
    {% if terlaris.is_empty() %}
    <p>Belum ada penjualan.</p>
    {% else %}
    <table class="rapat">
      <thead><tr><th>Produk</th><th class="angka">Terjual</th><th class="angka">Nilai</th></tr></thead>
      <tbody>
        {% for p in terlaris %}
        <tr><td>{{ p.nama }}</td><td class="angka">{{ p.jumlah }}</td><td class="angka">{{ p.nilai|rupiah }}</td></tr>
        {% endfor %}
      </tbody>
    </table>
    {% endif %}
  </section>
</div>

<section>
  <h2>Stok menipis</h2>
  {% if menipis.is_empty() %}
  <p>Semua stok aman.</p>
  {% else %}
  <table class="rapat">
    <thead><tr><th>Produk</th><th class="angka">Stok</th><th class="angka">Minimum</th><th></th></tr></thead>
    <tbody>
      {% for p in menipis %}
      <tr>
        <td>{{ p.nama }}</td>
        <td class="angka">{{ p.stok }} {{ p.satuan }}</td>
        <td class="angka">{{ p.stok_minimum }}</td>
        <td><a href="/stok/masuk?produk_id={{ p.id }}">Catat barang masuk</a></td>
      </tr>
      {% endfor %}
    </tbody>
  </table>
  {% if jumlah_menipis > menipis.len() %}
  <p><a href="/stok/menipis">Lihat semua ({{ jumlah_menipis }} produk)</a></p>
  {% endif %}
  {% endif %}
</section>
{% endblock %}
```
<!-- /berkas -->

**Ganti isi `src/routes/dasbor.rs`:**

<!-- berkas: src/routes/dasbor.rs dari tahap-6 -->
```rust
//! Dasbor pemilik: angka hari ini, tren omzet 7 hari, produk terlaris, dan
//! stok menipis.

use askama::Template;
use axum::extract::State;
use axum::response::IntoResponse;
use chrono::{Datelike, NaiveDate, Utc, Weekday};

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::laporan::{PenjualanHarian, Periode, ProdukTerlaris, RingkasanPenjualan};
use crate::models::produk::Produk;
use crate::services;
use crate::state::AppState;
use crate::util::waktu;
use crate::views::{Layout, filters, render};

/// Banyak produk menipis yang ditampilkan di dasbor; sisanya lewat tautan.
const MAKS_MENIPIS_DASBOR: usize = 10;

/// Satu batang grafik tren omzet.
pub struct BatangTren {
    label: String,
    omzet: i64,
    /// Lebar batang dalam persen (0–100) terhadap omzet tertinggi minggu itu.
    persen: i64,
}

/// Nama hari singkat dalam Bahasa Indonesia.
fn nama_hari(tanggal: NaiveDate) -> &'static str {
    match tanggal.weekday() {
        Weekday::Mon => "Sen",
        Weekday::Tue => "Sel",
        Weekday::Wed => "Rab",
        Weekday::Thu => "Kam",
        Weekday::Fri => "Jum",
        Weekday::Sat => "Sab",
        Weekday::Sun => "Min",
    }
}

/// Mengubah penjualan harian menjadi batang grafik. Lebar dihitung di Rust,
/// sehingga template dan CSS tidak perlu tahu cara menghitungnya.
fn buat_batang(harian: &[PenjualanHarian]) -> Vec<BatangTren> {
    let tertinggi = harian.iter().map(|h| h.omzet).max().unwrap_or(0);
    harian
        .iter()
        .map(|h| BatangTren {
            label: format!("{}, {}", nama_hari(h.tanggal), h.tanggal.format("%d/%m")),
            omzet: h.omzet,
            persen: h
                .omzet
                .checked_mul(100)
                .and_then(|n| n.checked_div(tertinggi))
                .unwrap_or(0),
        })
        .collect()
}

#[derive(Template)]
#[template(path = "dasbor/index.html")]
struct HalamanDasbor {
    layout: Layout,
    nama_toko: String,
    tanggal: String,
    hari_ini: RingkasanPenjualan,
    tren: Vec<BatangTren>,
    terlaris: Vec<ProdukTerlaris>,
    menipis: Vec<Produk>,
    jumlah_menipis: usize,
}

/// `GET /dasbor`
pub async fn index(
    State(state): State<AppState>,
    Pemilik(pengguna): Pemilik,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let hari_ini = waktu::hari_ini(Utc::now(), zona);
    let periode_hari_ini = Periode::satu_hari(hari_ini);
    let seminggu = Periode::hari_terakhir(hari_ini, 7);

    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    let ringkasan = services::laporan::ringkasan(&state.db, &periode_hari_ini, zona).await?;
    let harian = services::laporan::per_hari(&state.db, &seminggu, zona).await?;
    let terlaris = services::laporan::produk_terlaris(&state.db, &seminggu, zona, 5).await?;
    let mut menipis = services::stok::produk_menipis(&state.db).await?;
    let jumlah_menipis = menipis.len();
    menipis.truncate(MAKS_MENIPIS_DASBOR);

    render(&HalamanDasbor {
        layout: Layout::baru("Dasbor", "dasbor", &pengguna),
        nama_toko: pengaturan.nama_toko,
        tanggal: waktu::format_tanggal_saja(&hari_ini),
        hari_ini: ringkasan,
        tren: buat_batang(&harian),
        terlaris,
        menipis,
        jumlah_menipis,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lebar_batang_relatif_terhadap_omzet_tertinggi() {
        let hari = |tanggal: &str, omzet| PenjualanHarian {
            tanggal: waktu::parse_tanggal(tanggal).unwrap(),
            omzet,
            jumlah_transaksi: 0,
            laba_kotor: 0,
        };
        let batang = buat_batang(&[hari("2026-12-03", 20_000), hari("2026-12-04", 50_000)]);
        assert_eq!(batang[0].persen, 40);
        assert_eq!(batang[1].persen, 100);
        assert_eq!(batang[1].label, "Jum, 04/12");

        // Minggu tanpa penjualan: semua batang 0, tanpa pembagian dengan nol.
        let kosong = buat_batang(&[hari("2026-12-04", 0)]);
        assert_eq!(kosong[0].persen, 0);
    }
}
```
<!-- /berkas -->

**Grafik batang tanpa library.** `buat_batang` menghitung lebar setiap batang
dalam persen terhadap omzet tertinggi minggu itu:

```rust
// src/routes/dasbor.rs
.checked_mul(100)
.and_then(|n| n.checked_div(tertinggi))
```

`checked_div` mengembalikan `None` jika `tertinggi` bernilai 0 (minggu tanpa
penjualan), jadi tidak ada panic karena pembagian dengan nol. Template cukup
memakai angka itu sebagai lebar:

```html
<!-- templates/dasbor/index.html -->
<div class="batang-wadah"><div class="batang" style="width: {{ b.persen }}%"></div></div>
```

`nama_hari` mengembalikan `&'static str` seperti `"Sen"` dan `"Sel"`, teks tetap
yang hidup selama program berjalan (bab [A10](A10-lifetime.md)).

## Langkah 6 — Laporan dan ekspor CSV

**Buat `templates/laporan/penjualan.html`:**

<!-- berkas: templates/laporan/penjualan.html dari tahap-6 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Laporan penjualan</h1>
  <p>Periode {{ judul_periode }}. Hanya transaksi selesai yang dihitung.</p>
</hgroup>

<form method="get" action="/laporan/penjualan" class="filter">
  <div>
    <label for="dari">Dari tanggal</label>
    <input type="date" id="dari" name="dari" value="{{ dari }}" required>
  </div>
  <div>
    <label for="sampai">Sampai tanggal</label>
    <input type="date" id="sampai" name="sampai" value="{{ sampai }}" required>
  </div>
  <div><button type="submit" class="secondary">Tampilkan</button></div>
  <div><a href="{{ url_csv }}" role="button" class="outline">Ekspor CSV</a></div>
</form>

<section class="kartu-angka" aria-label="Ringkasan periode">
  <article><small>Omzet</small><div class="nilai">{{ ringkasan.omzet|rupiah }}</div></article>
  <article><small>Jumlah transaksi</small><div class="nilai">{{ ringkasan.jumlah_transaksi }}</div></article>
  <article><small>Rata-rata per transaksi</small><div class="nilai">{{ ringkasan.rata_rata|rupiah }}</div></article>
  <article><small>Laba kotor</small><div class="nilai">{{ ringkasan.laba_kotor|rupiah }}</div></article>
</section>

<div class="grid">
  <section>
    <h2>Per kategori</h2>
    <table class="rapat">
      <tbody>
        {% for k in kategori.baris %}
        <tr><td>{{ k.nama_kategori }}</td><td class="angka">{{ k.nilai|rupiah }}</td></tr>
        {% endfor %}
        <tr><td>Diskon</td><td class="angka">-{{ kategori.diskon|rupiah }}</td></tr>
      </tbody>
      <tfoot><tr><th>Total</th><th class="angka">{{ kategori.total|rupiah }}</th></tr></tfoot>
    </table>
  </section>
  <section>
    <h2>Per metode bayar</h2>
    {% if metode.is_empty() %}
    <p>Belum ada penjualan.</p>
    {% else %}
    <table class="rapat">
      <thead><tr><th>Metode</th><th class="angka">Transaksi</th><th class="angka">Nilai</th></tr></thead>
      <tbody>
        {% for m in metode %}
        <tr><td>{{ m.metode_bayar }}</td><td class="angka">{{ m.jumlah_transaksi }}</td><td class="angka">{{ m.nilai|rupiah }}</td></tr>
        {% endfor %}
      </tbody>
    </table>
    {% endif %}
  </section>
</div>

<section>
  <h2>Produk terlaris</h2>
  {% if terlaris.is_empty() %}
  <p>Belum ada penjualan.</p>
  {% else %}
  <table class="rapat">
    <thead><tr><th>Produk</th><th class="angka">Terjual</th><th class="angka">Nilai penjualan</th></tr></thead>
    <tbody>
      {% for p in terlaris %}
      <tr><td>{{ p.nama }}</td><td class="angka">{{ p.jumlah }}</td><td class="angka">{{ p.nilai|rupiah }}</td></tr>
      {% endfor %}
    </tbody>
  </table>
  {% endif %}
</section>

<section>
  <h2>Per hari</h2>
  <div class="overflow-auto">
  <table class="rapat">
    <thead><tr><th>Tanggal</th><th class="angka">Transaksi</th><th class="angka">Omzet</th><th class="angka">Laba kotor</th></tr></thead>
    <tbody>
      {% for h in harian %}
      <tr>
        <td>{{ h.tanggal.format("%d/%m/%Y") }}</td>
        <td class="angka">{{ h.jumlah_transaksi }}</td>
        <td class="angka">{{ h.omzet|rupiah }}</td>
        <td class="angka">{{ h.laba_kotor|rupiah }}</td>
      </tr>
      {% endfor %}
    </tbody>
  </table>
  </div>
</section>
{% endblock %}
```
<!-- /berkas -->

Tombol **Ekspor CSV** adalah tautan biasa ke `/laporan/penjualan.csv` dengan
periode yang sama.

**Buat `src/routes/laporan.rs`:**

<!-- berkas: src/routes/laporan.rs dari tahap-6 -->
```rust
//! Laporan penjualan periode dan ekspor CSV (khusus pemilik).

use askama::Template;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::laporan::{
    PenjualanHarian, PenjualanMetode, Periode, ProdukTerlaris, RincianKategori, RingkasanPenjualan,
};
use crate::services;
use crate::state::AppState;
use crate::util::waktu;
use crate::views::{Layout, filters, render};

/// Banyak produk terlaris yang ditampilkan di laporan.
const MAKS_TERLARIS_LAPORAN: i64 = 10;

#[derive(Debug, Default, Deserialize)]
pub struct ParamLaporan {
    dari: Option<String>,
    sampai: Option<String>,
}

/// Bulan berjalan: tanggal 1 sampai hari ini.
fn periode_bawaan(hari_ini: NaiveDate) -> Periode {
    Periode {
        dari: waktu::awal_bulan(hari_ini),
        sampai: hari_ini,
    }
}

/// Membaca periode dari query string. Tanpa isian berarti bulan berjalan;
/// isian yang tidak sah menghasilkan pesan.
fn baca_periode(param: &ParamLaporan, hari_ini: NaiveDate) -> Result<Periode, String> {
    let kosong = |t: &Option<String>| t.as_deref().map(str::trim).unwrap_or("").is_empty();
    if kosong(&param.dari) && kosong(&param.sampai) {
        return Ok(periode_bawaan(hari_ini));
    }
    let tanggal = |t: &Option<String>, nama: &str| {
        t.as_deref()
            .and_then(waktu::parse_tanggal)
            .ok_or_else(|| format!("Tanggal {nama} tidak valid"))
    };
    Periode::baru(
        tanggal(&param.dari, "awal")?,
        tanggal(&param.sampai, "akhir")?,
    )
}

#[derive(Template)]
#[template(path = "laporan/penjualan.html")]
struct HalamanLaporan {
    layout: Layout,
    dari: String,
    sampai: String,
    judul_periode: String,
    ringkasan: RingkasanPenjualan,
    harian: Vec<PenjualanHarian>,
    terlaris: Vec<ProdukTerlaris>,
    kategori: RincianKategori,
    metode: Vec<PenjualanMetode>,
    url_csv: String,
}

/// `GET /laporan/penjualan?dari=&sampai=`
pub async fn penjualan(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamLaporan>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let hari_ini = waktu::hari_ini(Utc::now(), zona);
    let mut layout = Layout::baru("Laporan penjualan", "laporan", &pemilik);
    let periode = match baca_periode(&param, hari_ini) {
        Ok(periode) => periode,
        Err(pesan) => {
            layout = layout.dengan_pesan_gagal(format!("{pesan}. Menampilkan bulan berjalan."));
            periode_bawaan(hari_ini)
        }
    };

    let ringkasan = services::laporan::ringkasan(&state.db, &periode, zona).await?;
    let harian = services::laporan::per_hari(&state.db, &periode, zona).await?;
    let terlaris =
        services::laporan::produk_terlaris(&state.db, &periode, zona, MAKS_TERLARIS_LAPORAN)
            .await?;
    let kategori = services::laporan::per_kategori(&state.db, &periode, zona).await?;
    let metode = services::laporan::per_metode(&state.db, &periode, zona).await?;

    render(&HalamanLaporan {
        layout,
        dari: periode.dari.to_string(),
        sampai: periode.sampai.to_string(),
        judul_periode: format!(
            "{} – {}",
            waktu::format_tanggal_saja(&periode.dari),
            waktu::format_tanggal_saja(&periode.sampai)
        ),
        ringkasan,
        harian,
        terlaris,
        kategori,
        metode,
        url_csv: format!(
            "/laporan/penjualan.csv?dari={}&sampai={}",
            periode.dari, periode.sampai
        ),
    })
}

/// `GET /laporan/penjualan.csv?dari=&sampai=`
pub async fn penjualan_csv(
    State(state): State<AppState>,
    Pemilik(_pemilik): Pemilik,
    Query(param): Query<ParamLaporan>,
) -> Result<Response, AppError> {
    let zona = state.config.zona_waktu;
    let hari_ini = waktu::hari_ini(Utc::now(), zona);
    let periode = baca_periode(&param, hari_ini).map_err(AppError::Validasi)?;
    let isi = services::laporan::csv_penjualan(&state.db, &periode, zona).await?;

    let nama_file = format!("penjualan_{}_{}.csv", periode.dari, periode.sampai);
    let header = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{nama_file}\""),
        ),
    ];
    Ok((header, isi).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(dari: &str, sampai: &str) -> ParamLaporan {
        ParamLaporan {
            dari: Some(dari.to_string()),
            sampai: Some(sampai.to_string()),
        }
    }

    #[test]
    fn periode_bawaan_bulan_berjalan_dan_isian_salah_ditolak() {
        let hari_ini = waktu::parse_tanggal("2026-12-04").unwrap();
        let bawaan = baca_periode(&ParamLaporan::default(), hari_ini).unwrap();
        assert_eq!(bawaan.dari.to_string(), "2026-12-01");
        assert_eq!(bawaan.sampai, hari_ini);
        assert_eq!(baca_periode(&param("", ""), hari_ini).unwrap(), bawaan);

        assert!(baca_periode(&param("2026-12-05", "2026-12-01"), hari_ini).is_err());
        assert!(baca_periode(&param("2025-01-01", "2026-12-04"), hari_ini).is_err());
        assert!(baca_periode(&param("kemarin", "2026-12-04"), hari_ini).is_err());
        assert!(baca_periode(&param("2026-12-01", ""), hari_ini).is_err());
    }
}
```
<!-- /berkas -->

- `baca_periode` mengubah isian `?dari=&sampai=` menjadi `Periode`. Tanpa isian,
  `periode_bawaan` memakai awal bulan sampai hari ini.
- `penjualan_csv` menambahkan dua header: `Content-Type: text/csv` dan
  `Content-Disposition: attachment; filename="..."`. Header kedua membuat browser
  mengunduh file, bukan menampilkannya.

## Langkah 7 — Router, menu, dan CSS

**Ganti isi `src/routes/mod.rs`:**

<!-- beda: src/routes/mod.rs tahap-5..tahap-6 -->
```diff
@@ -19,6 +19,7 @@ pub mod beranda;
 pub mod dasbor;
 pub mod kasir;
 pub mod kategori;
+pub mod laporan;
 pub mod pengaturan;
 pub mod pengguna;
 pub mod produk;
@@ -103,6 +104,12 @@ pub fn router(state: AppState) -> Router {
             "/pengaturan",
             get(pengaturan::form).post(pengaturan::simpan),
         )
+        // Tahap 6
+        .route("/transaksi", get(transaksi::daftar))
+        .route("/transaksi/{id}", get(transaksi::detail))
+        .route("/transaksi/{id}/batal", post(transaksi::batal))
+        .route("/laporan/penjualan", get(laporan::penjualan))
+        .route("/laporan/penjualan.csv", get(laporan::penjualan_csv))
         .fallback(error::tidak_ditemukan)
         // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
         // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/mod.rs dari tahap-6 -->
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
pub mod laporan;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;
pub mod transaksi;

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
        // Tahap 5
        .route("/kasir/cari", get(kasir::cari))
        .route("/kasir/scan", post(kasir::scan))
        .route("/kasir/keranjang", post(kasir::tambah))
        .route("/kasir/keranjang/{produk_id}", post(kasir::ubah_jumlah))
        .route("/kasir/kosongkan", post(kasir::kosongkan))
        .route("/kasir/ringkasan", post(kasir::ringkasan))
        .route("/kasir/bayar", post(kasir::bayar))
        .route("/transaksi/{id}/struk", get(transaksi::struk))
        .route(
            "/pengaturan",
            get(pengaturan::form).post(pengaturan::simpan),
        )
        // Tahap 6
        .route("/transaksi", get(transaksi::daftar))
        .route("/transaksi/{id}", get(transaksi::detail))
        .route("/transaksi/{id}/batal", post(transaksi::batal))
        .route("/laporan/penjualan", get(laporan::penjualan))
        .route("/laporan/penjualan.csv", get(laporan::penjualan_csv))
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

**Ganti isi `templates/komponen/nav.html`:** tambahkan menu Transaksi dan Laporan.

<!-- beda: templates/komponen/nav.html tahap-5..tahap-6 -->
```diff
@@ -9,6 +9,7 @@
       <li><a href="/dasbor" {% if layout.menu == "dasbor" %}aria-current="page"{% endif %}>Dasbor</a></li>
       {% endif %}
       <li><a href="/kasir" {% if layout.menu == "kasir" %}aria-current="page"{% endif %}>Kasir</a></li>
+      <li><a href="/transaksi" {% if layout.menu == "transaksi" %}aria-current="page"{% endif %}>Transaksi</a></li>
       <li><a href="/produk" {% if layout.menu == "produk" %}aria-current="page"{% endif %}>Produk</a></li>
       {% if p.adalah_pemilik() %}
       <li>
@@ -26,6 +27,7 @@
       <li><a href="/stok/masuk" {% if layout.menu == "stok" %}aria-current="page"{% endif %}>Barang Masuk</a></li>
       {% endif %}
       {% if p.adalah_pemilik() %}
+      <li><a href="/laporan/penjualan" {% if layout.menu == "laporan" %}aria-current="page"{% endif %}>Laporan</a></li>
       <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
       <li><a href="/pengaturan" {% if layout.menu == "pengaturan" %}aria-current="page"{% endif %}>Pengaturan</a></li>
       {% endif %}
```
<!-- /beda -->

<!-- berkas: templates/komponen/nav.html dari tahap-6 -->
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
      <li><a href="/transaksi" {% if layout.menu == "transaksi" %}aria-current="page"{% endif %}>Transaksi</a></li>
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
      <li><a href="/laporan/penjualan" {% if layout.menu == "laporan" %}aria-current="page"{% endif %}>Laporan</a></li>
      <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
      <li><a href="/pengaturan" {% if layout.menu == "pengaturan" %}aria-current="page"{% endif %}>Pengaturan</a></li>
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

**Ganti isi `static/app.css`:**

<!-- beda: static/app.css tahap-5..tahap-6 -->
```diff
@@ -38,6 +38,7 @@ td button, td [role="button"] { margin: 0; padding: 0.2rem 0.6rem; font-size: 0.
 
 /* Filter di atas daftar: field berjajar. */
 .filter { display: grid; gap: 0 1rem; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); align-items: end; }
+.filter [role="button"] { display: block; margin-bottom: var(--pico-spacing); }
 
 /* Layar kasir: dua kolom di layar lebar, bertumpuk di layar kecil. */
 .layar-kasir { display: grid; gap: 1.5rem; }
```
<!-- /beda -->

<!-- berkas: static/app.css dari tahap-6 -->
```css
/* app.css: hanya layout kasir, struk di layar, indikator loading, notifikasi,
   badge, grafik batang dasbor, dan aturan cetak. Sisanya memakai Pico CSS. */

.merek { text-decoration: none; }
nav a[aria-current="page"] { font-weight: bold; text-decoration: underline; }
nav form { margin: 0; }
nav form button { margin: 0; padding: 0.25rem 0.75rem; }

/* Angka rata kanan dengan lebar digit yang sama, agar mudah dibandingkan. */
.angka { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }

/* Pesan sukses/gagal di atas halaman. */
.pesan { padding: 0.75rem 1rem; margin-bottom: 1rem; }
.pesan-sukses { border-left: 0.3rem solid var(--pico-ins-color); }
.pesan-gagal { border-left: 0.3rem solid var(--pico-del-color); }
#pesan-htmx:empty { display: none; }

/* Pesan error di bawah field form. */
.error-field { color: var(--pico-del-color); display: block; margin-top: -0.5rem; margin-bottom: 0.75rem; }

/* Indikator loading htmx: tersembunyi, tampil selama request berjalan. */
.htmx-indicator { opacity: 0; transition: opacity 200ms ease-in; }
.htmx-request .htmx-indicator, .htmx-request.htmx-indicator { opacity: 1; }

/* Notifikasi singkat saat request htmx gagal. */
#notifikasi { position: fixed; right: 1rem; bottom: 1rem; z-index: 100; display: grid; gap: 0.5rem; max-width: 24rem; }
.notifikasi { background: var(--pico-del-color); color: #fff; padding: 0.75rem 1rem; border-radius: var(--pico-border-radius); box-shadow: var(--pico-box-shadow); }

/* Badge status. */
.badge { display: inline-block; padding: 0.1rem 0.5rem; border-radius: 1rem; font-size: 0.8rem; border: 1px solid currentColor; white-space: nowrap; }
.badge-aktif, .badge-selesai { color: var(--pico-ins-color); }
.badge-nonaktif, .badge-batal, .badge-menipis { color: var(--pico-del-color); }

/* Tabel rapat untuk daftar panjang. */
table.rapat td, table.rapat th { padding: 0.35rem 0.5rem; }
td form, td fieldset { margin: 0; }
td button, td [role="button"] { margin: 0; padding: 0.2rem 0.6rem; font-size: 0.85rem; }

/* Filter di atas daftar: field berjajar. */
.filter { display: grid; gap: 0 1rem; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); align-items: end; }
.filter [role="button"] { display: block; margin-bottom: var(--pico-spacing); }

/* Layar kasir: dua kolom di layar lebar, bertumpuk di layar kecil. */
.layar-kasir { display: grid; gap: 1.5rem; }
@media (min-width: 1024px) {
  .layar-kasir { grid-template-columns: 3fr 2fr; }
}
.panel-kasir { margin: 0; }
#hasil-cari table { margin-bottom: 0; }
.keranjang-item { display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 0.25rem 0.75rem; padding: 0.5rem 0; margin: 0; border-bottom: 1px solid var(--pico-muted-border-color); }
.keranjang-item .nama { grid-column: 1 / -1; }
#keranjang h2 { margin: 0; font-size: 1.25rem; }
#keranjang .aksi-baris { justify-content: space-between; }
.metode-bayar { display: flex; flex-wrap: wrap; gap: 0 1.25rem; }
.metode-bayar legend { width: 100%; }
.catatan-ringkasan { color: var(--pico-muted-color); margin-bottom: 0.75rem; }
.keranjang-item fieldset[role="group"] { margin: 0; width: auto; }
.keranjang-item button { padding: 0.2rem 0.7rem; margin: 0; }
.keranjang-item output { padding: 0.2rem 0.8rem; min-width: 3rem; text-align: center; }
.ringkasan { display: grid; grid-template-columns: 1fr auto; gap: 0.25rem 1rem; margin: 0.75rem 0; }
.ringkasan .total { font-size: 1.4rem; font-weight: bold; }
.nominal-cepat { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 1rem; }
.nominal-cepat button { flex: 1; margin: 0; padding: 0.4rem; }
#tombol-bayar { width: 100%; font-size: 1.25rem; }

/* Kartu angka dasbor. */
.kartu-angka { display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); margin-bottom: 1.5rem; }
.kartu-angka article { margin: 0; }
.kartu-angka .nilai { font-size: 1.5rem; font-weight: bold; }

/* Grafik batang dari HTML dan CSS; lebar batang dihitung di Rust. */
.grafik-batang { display: grid; gap: 0.4rem; }
.batang-baris { display: grid; grid-template-columns: 6.5rem 1fr 8rem; gap: 0.5rem; align-items: center; }
.batang-wadah { background: var(--pico-muted-border-color); border-radius: 0.25rem; height: 1.25rem; }
.batang { background: var(--pico-primary-background); height: 100%; border-radius: 0.25rem; min-width: 1px; }

.halaman-error header strong { font-size: 1.5rem; }

/* Saat dicetak, sembunyikan navigasi dan tombol. */
@media print {
  body > header, nav, .tidak-dicetak, #notifikasi { display: none !important; }
}

/* Form satu kolom yang tidak terlalu lebar. */
.form-sempit, .kartu-login { max-width: 32rem; }
.kartu-login { margin: 2rem auto; }
.form-sedang { max-width: 44rem; }
.aksi-baris { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 1rem; }
td .aksi-baris { margin-bottom: 0; }
nav.paginasi { justify-content: space-between; }
```
<!-- /berkas -->

**Periksa:**

```bash
cargo check
cargo run
```

<!-- uji: cargo build -->

Buat beberapa transaksi di layar kasir (Tahap 5), lalu login sebagai pemilik:

1. **Dasbor** menampilkan angka hari ini, grafik 7 hari, produk terlaris, dan
   stok menipis.
2. **Transaksi** menampilkan riwayat. Buka satu transaksi, lalu batalkan dengan
   alasan. Stok produknya kembali bertambah, dan riwayat mutasi mencatat jenis
   "Pembatalan".
3. **Laporan** menampilkan angka bulan ini. Transaksi yang dibatalkan tidak ikut
   dihitung. Klik **Ekspor CSV** dan buka file-nya.
4. Login sebagai kasir: menu Transaksi hanya menampilkan transaksi kasir itu.

## Langkah 8 — Tes

**Ganti isi `tests/common/mod.rs`:**

<!-- beda: tests/common/mod.rs tahap-5..tahap-6 -->
```diff
@@ -223,3 +223,44 @@ pub fn bayar_tunai(dibayar: i64) -> kasir_umkm::services::transaksi::InputBayar
 pub async fn hitung_baris(db: &PgPool, sql: &'static str) -> i64 {
     sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
 }
+
+/// Waktu UTC untuk jam dinding WIB (UTC+7) tertentu.
+pub fn wib(
+    tahun: i32,
+    bulan: u32,
+    hari: u32,
+    jam: u32,
+    menit: u32,
+) -> chrono::DateTime<chrono::Utc> {
+    use chrono::TimeZone;
+    chrono_tz::Asia::Jakarta
+        .with_ymd_and_hms(tahun, bulan, hari, jam, menit, 0)
+        .unwrap()
+        .with_timezone(&chrono::Utc)
+}
+
+/// Membuat transaksi lewat keranjang dan `bayar`, pada waktu tertentu.
+pub async fn buat_transaksi(
+    db: &PgPool,
+    kasir_id: i64,
+    item: &[(i64, i32)],
+    input: kasir_umkm::services::transaksi::InputBayar,
+    sekarang: chrono::DateTime<chrono::Utc>,
+) -> i64 {
+    for &(produk_id, jumlah) in item {
+        isi_keranjang(db, kasir_id, produk_id, jumlah).await;
+    }
+    kasir_umkm::services::transaksi::bayar(db, kasir_id, &input, sekarang, chrono_tz::Asia::Jakarta)
+        .await
+        .unwrap()
+}
+
+/// `PenggunaLogin` untuk memanggil service secara langsung di tes.
+pub fn sebagai(id: i64, peran: Peran) -> kasir_umkm::models::pengguna::PenggunaLogin {
+    kasir_umkm::models::pengguna::PenggunaLogin {
+        id,
+        username: format!("pengguna{id}"),
+        nama: format!("Pengguna {id}"),
+        peran,
+    }
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>tests/common/mod.rs</code> setelah diubah</summary>

<!-- berkas: tests/common/mod.rs dari tahap-6 -->
```rust
//! Helper bersama untuk tes integrasi.
//!
//! Setiap file di `tests/` dikompilasi sebagai crate terpisah dan tidak semua
//! memakai setiap helper, jadi peringatan "fungsi tidak dipakai" dimatikan.
#![allow(dead_code)]

use std::path::PathBuf;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

use kasir_umkm::config::Config;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::pengguna::{self, PenggunaBaru};
use kasir_umkm::services::produk::{self, DataProduk};
use kasir_umkm::{AppState, buat_app};

/// Konfigurasi untuk tes. `DATABASE_URL` tidak dipakai karena pool sudah
/// diberikan oleh `#[sqlx::test]`.
pub fn config_tes() -> Config {
    Config {
        database_url: String::new(),
        alamat_server: "127.0.0.1:0".parse().unwrap(),
        base_url: "http://localhost:3000".to_string(),
        zona_waktu: chrono_tz::Asia::Jakarta,
        lama_sesi_jam: 12,
        cookie_secure: false,
        pemilik_username: None,
        pemilik_password: None,
        static_dir: PathBuf::from("static"),
    }
}

pub fn buat_state(db: PgPool) -> AppState {
    AppState::baru(db, config_tes())
}

pub fn app_tes(db: PgPool) -> Router {
    buat_app(buat_state(db))
}

/// Hasil request HTTP dalam bentuk yang mudah diperiksa.
pub struct Respons {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Respons {
    pub fn header(&self, nama: &str) -> Option<&str> {
        self.headers.get(nama).and_then(|v| v.to_str().ok())
    }
}

/// Mengirim satu request ke aplikasi tanpa membuka port jaringan.
///
/// `oneshot` memanggil router sekali seperti server sungguhan memanggilnya.
pub async fn kirim(app: &Router, request: Request<Body>) -> Respons {
    let respons = app.clone().oneshot(request).await.unwrap();
    let status = respons.status();
    let headers = respons.headers().clone();
    let bytes = respons.into_body().collect().await.unwrap().to_bytes();
    Respons {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).to_string(),
    }
}

/// Request GET sederhana.
pub fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

/// Request GET dengan cookie sesi.
pub fn get_dengan(uri: &str, cookie: &str) -> Request<Body> {
    Request::builder()
        .uri(uri)
        .header("cookie", cookie)
        .body(Body::empty())
        .unwrap()
}

/// Request POST berisi form (`application/x-www-form-urlencoded`).
pub fn post_form(uri: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

/// Menandai request seolah dikirim oleh htmx.
pub fn htmx(mut request: Request<Body>) -> Request<Body> {
    request
        .headers_mut()
        .insert("hx-request", "true".parse().unwrap());
    request
}

/// Password yang dipakai semua akun tes.
pub const PASSWORD_TES: &str = "password-rahasia";

/// Membuat akun dengan password `PASSWORD_TES`, mengembalikan id-nya.
pub async fn buat_pengguna(db: &PgPool, username: &str, peran: Peran) -> i64 {
    pengguna::buat(
        db,
        PenggunaBaru {
            username: username.to_string(),
            nama: format!("Nama {username}"),
            password: PASSWORD_TES.to_string(),
            peran,
        },
    )
    .await
    .unwrap()
}

/// Login lewat HTTP dan mengembalikan isi header `Cookie` (`sesi=...`).
pub async fn login(app: &Router, username: &str) -> String {
    let body = format!("username={username}&password={PASSWORD_TES}");
    let respons = kirim(app, post_form("/login", &body, None)).await;
    assert_eq!(
        respons.status,
        StatusCode::SEE_OTHER,
        "login {username} gagal"
    );
    let set_cookie = respons.header("set-cookie").expect("tidak ada set-cookie");
    // "sesi=abc...; HttpOnly; ..." -> "sesi=abc..."
    set_cookie.split(';').next().unwrap().to_string()
}

/// Membuat akun lalu login, mengembalikan (id, cookie).
pub async fn masuk_sebagai(
    db: &PgPool,
    app: &Router,
    username: &str,
    peran: Peran,
) -> (i64, String) {
    let id = buat_pengguna(db, username, peran).await;
    let cookie = login(app, username).await;
    (id, cookie)
}

/// Data produk sederhana untuk tes.
pub fn data_produk(nama: &str, harga_jual: i64) -> DataProduk {
    DataProduk {
        kategori_id: None,
        barcode: None,
        nama: nama.to_string(),
        satuan: "pcs".to_string(),
        harga_jual,
        harga_beli: harga_jual * 8 / 10,
        stok_minimum: 0,
    }
}

/// Membuat produk dengan stok awal tertentu, mengembalikan id-nya.
pub async fn buat_produk(
    db: &PgPool,
    nama: &str,
    harga_jual: i64,
    stok: i32,
    pengguna_id: i64,
) -> i64 {
    produk::buat(db, &data_produk(nama, harga_jual), stok, pengguna_id)
        .await
        .unwrap()
}

/// Stok produk saat ini langsung dari database.
pub async fn stok_produk(db: &PgPool, produk_id: i64) -> i32 {
    sqlx::query_scalar("SELECT stok FROM produk WHERE id = $1")
        .bind(produk_id)
        .fetch_one(db)
        .await
        .unwrap()
}

/// Jumlah seluruh mutasi stok sebuah produk (harus sama dengan stoknya).
pub async fn total_mutasi(db: &PgPool, produk_id: i64) -> i64 {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(jumlah), 0)::BIGINT FROM mutasi_stok WHERE produk_id = $1",
    )
    .bind(produk_id)
    .fetch_one(db)
    .await
    .unwrap()
}

/// Menambah produk ke keranjang kasir lewat service.
pub async fn isi_keranjang(db: &PgPool, kasir_id: i64, produk_id: i64, jumlah: i32) {
    kasir_umkm::services::keranjang::tambah(db, kasir_id, produk_id, jumlah)
        .await
        .unwrap();
}

/// Waktu tetap untuk tes: 3 Des 2026 17.30 UTC = 4 Des 2026 00.30 WIB.
pub fn waktu_tes() -> chrono::DateTime<chrono::Utc> {
    use chrono::TimeZone;
    chrono::Utc
        .with_ymd_and_hms(2026, 12, 3, 17, 30, 0)
        .unwrap()
}

/// Isian pembayaran tunai tanpa diskon.
pub fn bayar_tunai(dibayar: i64) -> kasir_umkm::services::transaksi::InputBayar {
    kasir_umkm::services::transaksi::InputBayar {
        diskon: 0,
        metode_bayar: kasir_umkm::models::transaksi::MetodeBayar::Tunai,
        dibayar: Some(dibayar),
    }
}

/// Jumlah baris di sebuah tabel (nama tabel ditulis tetap di tes, bukan input).
pub async fn hitung_baris(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

/// Waktu UTC untuk jam dinding WIB (UTC+7) tertentu.
pub fn wib(
    tahun: i32,
    bulan: u32,
    hari: u32,
    jam: u32,
    menit: u32,
) -> chrono::DateTime<chrono::Utc> {
    use chrono::TimeZone;
    chrono_tz::Asia::Jakarta
        .with_ymd_and_hms(tahun, bulan, hari, jam, menit, 0)
        .unwrap()
        .with_timezone(&chrono::Utc)
}

/// Membuat transaksi lewat keranjang dan `bayar`, pada waktu tertentu.
pub async fn buat_transaksi(
    db: &PgPool,
    kasir_id: i64,
    item: &[(i64, i32)],
    input: kasir_umkm::services::transaksi::InputBayar,
    sekarang: chrono::DateTime<chrono::Utc>,
) -> i64 {
    for &(produk_id, jumlah) in item {
        isi_keranjang(db, kasir_id, produk_id, jumlah).await;
    }
    kasir_umkm::services::transaksi::bayar(db, kasir_id, &input, sekarang, chrono_tz::Asia::Jakarta)
        .await
        .unwrap()
}

/// `PenggunaLogin` untuk memanggil service secara langsung di tes.
pub fn sebagai(id: i64, peran: Peran) -> kasir_umkm::models::pengguna::PenggunaLogin {
    kasir_umkm::models::pengguna::PenggunaLogin {
        id,
        username: format!("pengguna{id}"),
        nama: format!("Pengguna {id}"),
        peran,
    }
}
```
<!-- /berkas -->

</details>

**Buat `tests/riwayat.rs`:**

<!-- berkas: tests/riwayat.rs dari tahap-6 -->
```rust
//! Tes Tahap 6: riwayat transaksi, detail, dan pembatalan.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::transaksi::StatusTransaksi;
use kasir_umkm::services::transaksi::{self, FilterTransaksi};
use sqlx::PgPool;

struct Data {
    pemilik: i64,
    kasir1: i64,
    kasir2: i64,
    teh: i64,
    t1: i64,
    t2: i64,
}

async fn siapkan(db: &PgPool) -> Data {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir1 = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let kasir2 = buat_pengguna(db, "kasir2", Peran::Kasir).await;
    let teh = buat_produk(db, "Teh botol", 10_000, 20, pemilik).await;
    let t1 = buat_transaksi(
        db,
        kasir1,
        &[(teh, 2)],
        bayar_tunai(20_000),
        wib(2026, 12, 3, 10, 0),
    )
    .await;
    let t2 = buat_transaksi(
        db,
        kasir2,
        &[(teh, 3)],
        bayar_tunai(30_000),
        wib(2026, 12, 4, 0, 30),
    )
    .await;
    Data {
        pemilik,
        kasir1,
        kasir2,
        teh,
        t1,
        t2,
    }
}

#[sqlx::test]
async fn pembatalan_mengembalikan_stok_dan_tidak_bisa_diulang(db: PgPool) {
    let d = siapkan(&db).await;
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);
    assert_eq!(stok_produk(&db, d.teh).await, 15);

    transaksi::batalkan(
        &db,
        d.t1,
        "  Salah input  ",
        &pemilik,
        wib(2026, 12, 4, 8, 0),
    )
    .await
    .unwrap();
    assert_eq!(stok_produk(&db, d.teh).await, 17);
    assert_eq!(total_mutasi(&db, d.teh).await, 17);

    let t = transaksi::ambil(&db, d.t1, &pemilik).await.unwrap();
    assert_eq!(t.status, StatusTransaksi::Batal);
    assert_eq!(t.alasan_batal.as_deref(), Some("Salah input"));
    assert_eq!(t.dibatalkan_oleh, Some(d.pemilik));
    assert_eq!(t.dibatalkan_pada, Some(wib(2026, 12, 4, 8, 0)));

    let mutasi: (i32, Option<i64>) =
        sqlx::query_as("SELECT jumlah, transaksi_id FROM mutasi_stok WHERE jenis = 'pembatalan'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(mutasi, (2, Some(d.t1)));

    // Membatalkan dua kali: Konflik, dan stok tidak bertambah lagi.
    let lagi = transaksi::batalkan(&db, d.t1, "Lagi", &pemilik, Utc::now()).await;
    assert!(matches!(lagi, Err(AppError::Konflik(_))));
    assert_eq!(stok_produk(&db, d.teh).await, 17);
}

#[sqlx::test]
async fn pembatalan_bersamaan_hanya_satu_yang_berhasil(db: PgPool) {
    let d = siapkan(&db).await;
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);
    let (a, b) = tokio::join!(
        transaksi::batalkan(&db, d.t2, "A", &pemilik, Utc::now()),
        transaksi::batalkan(&db, d.t2, "B", &pemilik, Utc::now()),
    );
    assert!(a.is_ok() != b.is_ok(), "a={a:?} b={b:?}");
    assert_eq!(stok_produk(&db, d.teh).await, 18);
}

#[sqlx::test]
async fn aturan_pembatalan(db: PgPool) {
    let d = siapkan(&db).await;
    let kasir = sebagai(d.kasir1, Peran::Kasir);
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);

    let hasil = transaksi::batalkan(&db, d.t1, "Saya kasirnya", &kasir, Utc::now()).await;
    assert!(matches!(hasil, Err(AppError::Terlarang)));
    let hasil = transaksi::batalkan(&db, d.t1, "   ", &pemilik, Utc::now()).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
    let hasil = transaksi::batalkan(&db, 999_999, "x", &pemilik, Utc::now()).await;
    assert!(matches!(hasil, Err(AppError::TidakDitemukan)));
    assert_eq!(stok_produk(&db, d.teh).await, 15);
}

#[sqlx::test]
async fn batal_lewat_htmx(db: PgPool) {
    let d = siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let cookie_kasir = login(&app, "kasir1").await;
    let uri = format!("/transaksi/{}/batal", d.t1);

    // Kasir tidak boleh membatalkan, walaupun transaksinya sendiri.
    let respons = kirim(&app, htmx(post_form(&uri, "alasan=x", Some(&cookie_kasir)))).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    // Alasan kosong: pesan di #pesan-htmx dengan status 200.
    let respons = kirim(&app, htmx(post_form(&uri, "alasan=", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-htmx"));
    assert!(respons.body.contains("Alasan pembatalan"));

    let respons = kirim(
        &app,
        htmx(post_form(&uri, "alasan=Pelanggan+batal", Some(&cookie))),
    )
    .await;
    let tujuan = format!("/transaksi/{}?pesan=transaksi-dibatalkan", d.t1);
    assert_eq!(respons.header("hx-redirect"), Some(tujuan.as_str()));

    let detail = kirim(&app, get_dengan(&tujuan, &cookie)).await;
    assert!(detail.body.contains("DIBATALKAN"));
    assert!(detail.body.contains("Pelanggan batal"));
    assert!(detail.body.contains("stok dikembalikan"));
    assert!(!detail.body.contains("Batalkan transaksi</button>"));

    let struk = kirim(
        &app,
        get_dengan(&format!("/transaksi/{}/struk", d.t1), &cookie),
    )
    .await;
    assert!(struk.body.contains("DIBATALKAN"));

    // Form biasa (tanpa htmx) setelah batal: Konflik sebagai halaman 422.
    let respons = kirim(&app, post_form(&uri, "alasan=Lagi", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("sudah dibatalkan"));
}

#[sqlx::test]
async fn kasir_hanya_melihat_transaksinya_sendiri(db: PgPool) {
    let d = siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie_kasir = login(&app, "kasir1").await;
    let cookie = login(&app, "pemilik").await;

    let respons = kirim(&app, get_dengan("/transaksi", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains(&format!("/transaksi/{}\"", d.t1)));
    assert!(!respons.body.contains(&format!("/transaksi/{}\"", d.t2)));

    // Mengirim filter kasir lain tetap hanya menampilkan transaksinya sendiri.
    let uri = format!("/transaksi?kasir={}", d.kasir2);
    let respons = kirim(&app, get_dengan(&uri, &cookie_kasir)).await;
    assert!(!respons.body.contains(&format!("/transaksi/{}\"", d.t2)));

    for uri in [
        format!("/transaksi/{}", d.t2),
        format!("/transaksi/{}/struk", d.t2),
    ] {
        assert_eq!(
            kirim(&app, get_dengan(&uri, &cookie_kasir)).await.status,
            StatusCode::NOT_FOUND,
            "{uri}"
        );
        assert_eq!(
            kirim(&app, get_dengan(&uri, &cookie)).await.status,
            StatusCode::OK
        );
    }

    // Detail: kasir tidak melihat laba kotor; pemilik melihat.
    let uri = format!("/transaksi/{}", d.t1);
    let milik_kasir = kirim(&app, get_dengan(&uri, &cookie_kasir)).await;
    assert_eq!(milik_kasir.status, StatusCode::OK);
    assert!(!milik_kasir.body.contains("Laba kotor"));
    assert!(!milik_kasir.body.contains("Batalkan transaksi"));
    let milik_pemilik = kirim(&app, get_dengan(&uri, &cookie)).await;
    assert!(milik_pemilik.body.contains("Laba kotor"));
    assert!(milik_pemilik.body.contains("Rp4.000"));
    assert!(milik_pemilik.body.contains("Batalkan transaksi"));
}

#[sqlx::test]
async fn filter_riwayat_tanggal_kasir_dan_status(db: PgPool) {
    let d = siapkan(&db).await;
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);
    transaksi::batalkan(&db, d.t1, "Uji", &pemilik, Utc::now())
        .await
        .unwrap();

    let id = |h: kasir_umkm::models::Halaman<kasir_umkm::models::transaksi::Transaksi>| {
        h.isi.into_iter().map(|t| t.id).collect::<Vec<_>>()
    };

    let semua = transaksi::daftar(&db, &FilterTransaksi::default(), &pemilik, 1)
        .await
        .unwrap();
    assert_eq!(id(semua), vec![d.t2, d.t1], "terbaru lebih dulu");

    let tanggal = waktu_hari("2026-12-04");
    let f = FilterTransaksi {
        dari: Some(tanggal.0),
        sampai: Some(tanggal.1),
        ..FilterTransaksi::default()
    };
    assert_eq!(
        id(transaksi::daftar(&db, &f, &pemilik, 1).await.unwrap()),
        vec![d.t2]
    );

    let f = FilterTransaksi {
        kasir_id: Some(d.kasir1),
        ..FilterTransaksi::default()
    };
    assert_eq!(
        id(transaksi::daftar(&db, &f, &pemilik, 1).await.unwrap()),
        vec![d.t1]
    );

    let f = FilterTransaksi {
        status: Some(StatusTransaksi::Selesai),
        ..FilterTransaksi::default()
    };
    assert_eq!(
        id(transaksi::daftar(&db, &f, &pemilik, 1).await.unwrap()),
        vec![d.t2]
    );

    // Lewat halaman: filter tanggal memakai tanggal lokal WIB.
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let respons = kirim(
        &app,
        get_dengan("/transaksi?dari=2026-12-04&sampai=2026-12-04", &cookie),
    )
    .await;
    assert!(respons.body.contains("04/12/2026 00:30"));
    assert!(!respons.body.contains("03/12/2026 10:00"));
    let respons = kirim(&app, get_dengan("/transaksi?status=batal", &cookie)).await;
    assert!(respons.body.contains("badge-batal"));
    assert!(!respons.body.contains("badge-selesai"));
}

fn waktu_hari(tanggal: &str) -> (chrono::DateTime<Utc>, chrono::DateTime<Utc>) {
    let t = kasir_umkm::util::waktu::parse_tanggal(tanggal).unwrap();
    kasir_umkm::util::waktu::rentang_utc(t, t, chrono_tz::Asia::Jakarta)
}
```
<!-- /berkas -->

`pembatalan_bersamaan_hanya_satu_yang_berhasil` menjalankan dua pembatalan
dengan `tokio::join!`, seperti tes balapan di Tahap 5, lalu memeriksa bahwa stok
hanya dikembalikan sekali.

**Buat `tests/laporan.rs`:**

<!-- berkas: tests/laporan.rs dari tahap-6 -->
```rust
//! Tes Tahap 6: angka laporan, dasbor, dan ekspor CSV.
//!
//! Data terkendali (harga beli = 80% harga jual):
//! - T1 kasir1, 3 Des 10.00 WIB: Teh botol × 2 = 20.000, tunai. Modal 16.000.
//! - T2 kasir2, 4 Des 00.30 WIB (3 Des 17.30 UTC): Roti × 3 = 15.000, diskon 1.000,
//!   total 14.000, QRIS. Modal 12.000.
//! - T3 kasir1, 4 Des 09.00 WIB: Teh botol × 1 + Roti × 1 = 15.000, tunai. Modal 12.000.
//! - T4 kasir1, 4 Des 12.00 WIB: Teh botol × 5 = 50.000, lalu DIBATALKAN.
//!
//! Omzet 49.000, 3 transaksi, rata-rata 16.333, laba kotor 9.000.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use chrono_tz::Asia::Jakarta;
use common::*;
use kasir_umkm::models::laporan::{Periode, RingkasanPenjualan};
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::transaksi::MetodeBayar;
use kasir_umkm::services::transaksi::InputBayar;
use kasir_umkm::services::{laporan, produk, transaksi};
use kasir_umkm::util::waktu;
use sqlx::PgPool;

struct Data {
    teh: i64,
    t2: i64,
}

async fn siapkan(db: &PgPool) -> Data {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir1 = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let kasir2 = buat_pengguna(db, "kasir2", Peran::Kasir).await;

    let minuman = produk::buat_kategori(db, "Minuman").await.unwrap();
    let mut data = data_produk("Teh botol", 10_000);
    data.kategori_id = Some(minuman);
    let teh = produk::buat(db, &data, 100, pemilik).await.unwrap();
    let roti = buat_produk(db, "Roti", 5_000, 100, pemilik).await;

    buat_transaksi(
        db,
        kasir1,
        &[(teh, 2)],
        bayar_tunai(20_000),
        wib(2026, 12, 3, 10, 0),
    )
    .await;
    let qris = InputBayar {
        diskon: 1_000,
        metode_bayar: MetodeBayar::Qris,
        dibayar: None,
    };
    let t2 = buat_transaksi(db, kasir2, &[(roti, 3)], qris, wib(2026, 12, 4, 0, 30)).await;
    buat_transaksi(
        db,
        kasir1,
        &[(teh, 1), (roti, 1)],
        bayar_tunai(20_000),
        wib(2026, 12, 4, 9, 0),
    )
    .await;
    let t4 = buat_transaksi(
        db,
        kasir1,
        &[(teh, 5)],
        bayar_tunai(50_000),
        wib(2026, 12, 4, 12, 0),
    )
    .await;
    transaksi::batalkan(
        db,
        t4,
        "Salah input",
        &sebagai(pemilik, Peran::Pemilik),
        Utc::now(),
    )
    .await
    .unwrap();

    Data { teh, t2 }
}

fn periode(dari: &str, sampai: &str) -> Periode {
    Periode::baru(
        waktu::parse_tanggal(dari).unwrap(),
        waktu::parse_tanggal(sampai).unwrap(),
    )
    .unwrap()
}

#[sqlx::test]
async fn ringkasan_hanya_menghitung_transaksi_selesai(db: PgPool) {
    let data = siapkan(&db).await;
    let r = laporan::ringkasan(&db, &periode("2026-12-03", "2026-12-04"), Jakarta)
        .await
        .unwrap();
    assert_eq!(
        r,
        RingkasanPenjualan {
            omzet: 49_000,
            jumlah_transaksi: 3,
            rata_rata: 16_333,
            laba_kotor: 9_000,
        }
    );
    // Stok teh: 100 − 2 − 1 − 5 + 5 (dibatalkan) = 97.
    assert_eq!(stok_produk(&db, data.teh).await, 97);
    assert_eq!(total_mutasi(&db, data.teh).await, 97);
}

#[sqlx::test]
async fn transaksi_00_30_wib_masuk_tanggal_lokal(db: PgPool) {
    siapkan(&db).await;
    let tgl3 = laporan::ringkasan(&db, &periode("2026-12-03", "2026-12-03"), Jakarta)
        .await
        .unwrap();
    let tgl4 = laporan::ringkasan(&db, &periode("2026-12-04", "2026-12-04"), Jakarta)
        .await
        .unwrap();
    assert_eq!((tgl3.omzet, tgl3.jumlah_transaksi), (20_000, 1));
    assert_eq!((tgl4.omzet, tgl4.jumlah_transaksi), (29_000, 2));

    let harian = laporan::per_hari(&db, &periode("2026-12-02", "2026-12-05"), Jakarta)
        .await
        .unwrap();
    let ringkas: Vec<(String, i64, i64, i64)> = harian
        .iter()
        .map(|h| {
            (
                h.tanggal.to_string(),
                h.omzet,
                h.jumlah_transaksi,
                h.laba_kotor,
            )
        })
        .collect();
    assert_eq!(
        ringkas,
        vec![
            ("2026-12-02".to_string(), 0, 0, 0),
            ("2026-12-03".to_string(), 20_000, 1, 4_000),
            ("2026-12-04".to_string(), 29_000, 2, 5_000),
            ("2026-12-05".to_string(), 0, 0, 0),
        ]
    );
    // Jumlah per hari sama dengan ringkasan periode.
    let total: i64 = harian.iter().map(|h| h.omzet).sum();
    assert_eq!(total, 49_000);
}

#[sqlx::test]
async fn produk_terlaris_kategori_dan_metode(db: PgPool) {
    siapkan(&db).await;
    let p = periode("2026-12-03", "2026-12-04");

    let terlaris = laporan::produk_terlaris(&db, &p, Jakarta, 5).await.unwrap();
    let ringkas: Vec<(&str, i64, i64)> = terlaris
        .iter()
        .map(|t| (t.nama.as_str(), t.jumlah, t.nilai))
        .collect();
    assert_eq!(ringkas, vec![("Roti", 4, 20_000), ("Teh botol", 3, 30_000)]);

    let kategori = laporan::per_kategori(&db, &p, Jakarta).await.unwrap();
    let baris: Vec<(&str, i64)> = kategori
        .baris
        .iter()
        .map(|k| (k.nama_kategori.as_str(), k.nilai))
        .collect();
    assert_eq!(baris, vec![("Minuman", 30_000), ("Tanpa kategori", 20_000)]);
    assert_eq!(kategori.diskon, 1_000);
    assert_eq!(kategori.total, 49_000, "Σ kategori − diskon = omzet");

    let metode = laporan::per_metode(&db, &p, Jakarta).await.unwrap();
    let baris: Vec<(MetodeBayar, i64, i64)> = metode
        .iter()
        .map(|m| (m.metode_bayar, m.jumlah_transaksi, m.nilai))
        .collect();
    assert_eq!(
        baris,
        vec![
            (MetodeBayar::Tunai, 2, 35_000),
            (MetodeBayar::Qris, 1, 14_000)
        ]
    );
}

#[sqlx::test]
async fn laporan_kosong_tanpa_pembagian_nol(db: PgPool) {
    let r = laporan::ringkasan(&db, &periode("2026-12-01", "2026-12-31"), Jakarta)
        .await
        .unwrap();
    assert_eq!(r, RingkasanPenjualan::default());
    let kategori = laporan::per_kategori(&db, &periode("2026-12-01", "2026-12-31"), Jakarta)
        .await
        .unwrap();
    assert!(kategori.baris.is_empty());
    assert_eq!(kategori.total, 0);
}

#[sqlx::test]
async fn halaman_laporan_menampilkan_angka_periode(db: PgPool) {
    siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;

    let respons = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan?dari=2026-12-03&sampai=2026-12-04",
            &cookie,
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    for teks in [
        "Rp49.000",
        "Rp16.333",
        "Rp9.000",
        "Tanpa kategori",
        "QRIS",
        "04/12/2026",
    ] {
        assert!(respons.body.contains(teks), "{teks}");
    }
    assert!(
        respons
            .body
            .contains("/laporan/penjualan.csv?dari=2026-12-03&#38;sampai=2026-12-04")
    );

    let terlalu_lama = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan?dari=2025-01-01&sampai=2026-12-04",
            &cookie,
        ),
    )
    .await;
    assert_eq!(terlalu_lama.status, StatusCode::OK);
    assert!(
        terlalu_lama
            .body
            .contains("Rentang laporan paling lama 366 hari")
    );
}

#[sqlx::test]
async fn ekspor_csv_untuk_excel_indonesia(db: PgPool) {
    let data = siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;

    let respons = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan.csv?dari=2026-12-03&sampai=2026-12-04",
            &cookie,
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(
        respons.header("content-type"),
        Some("text/csv; charset=utf-8")
    );
    assert_eq!(
        respons.header("content-disposition"),
        Some("attachment; filename=\"penjualan_2026-12-03_2026-12-04.csv\"")
    );
    assert!(respons.body.starts_with('\u{feff}'), "diawali BOM UTF-8");

    let baris: Vec<&str> = respons
        .body
        .trim_start_matches('\u{feff}')
        .lines()
        .collect();
    assert_eq!(
        baris[0],
        "Tanggal;Nomor;Kasir;Metode;Subtotal;Diskon;Total;Laba kotor"
    );
    assert_eq!(baris.len(), 4, "3 transaksi selesai, yang batal tidak ikut");
    assert_eq!(
        baris[2],
        format!(
            "04/12/2026 00:30;TRX-20261204-{:06};Nama kasir2;QRIS;15000;1000;14000;2000",
            data.t2
        )
    );

    let salah = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan.csv?dari=2026-12-05&sampai=2026-12-01",
            &cookie,
        ),
    )
    .await;
    assert_eq!(salah.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn dasbor_menampilkan_penjualan_hari_ini(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let mut data = data_produk("Kopi susu", 12_345);
    data.stok_minimum = 50;
    let kopi = produk::buat(&db, &data, 10, pemilik).await.unwrap();
    buat_transaksi(&db, pemilik, &[(kopi, 1)], bayar_tunai(20_000), Utc::now()).await;

    let respons = kirim(&app, get_dengan("/dasbor", &cookie)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Omzet hari ini"));
    assert!(respons.body.contains("Rp12.345"));
    assert!(respons.body.contains("style=\"width: 100%\""));
    // Produk terlaris dan stok menipis (stok 9 di bawah minimum 50).
    assert!(respons.body.contains("Kopi susu"));
    assert!(respons.body.contains("Catat barang masuk"));

    assert_eq!(
        kirim(&app, get_dengan("/dasbor", &cookie_kasir))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn laporan_khusus_pemilik(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    for uri in ["/laporan/penjualan", "/laporan/penjualan.csv"] {
        assert_eq!(
            kirim(&app, get_dengan(uri, &cookie_kasir)).await.status,
            StatusCode::FORBIDDEN,
            "{uri}"
        );
        assert_eq!(
            kirim(&app, get(uri)).await.header("location"),
            Some("/login")
        );
    }
}
```
<!-- /berkas -->

Tes laporan memakai data terkendali: beberapa transaksi dengan angka yang mudah
dihitung manual, termasuk satu transaksi dibatalkan dan satu transaksi tepat
setelah tengah malam WIB. Angka yang diharapkan ditulis langsung di tes, sehingga
setiap perubahan cara menghitung langsung ketahuan.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Tes library kini `41 passed` (termasuk tes `buat_batang` dan `baca_periode` di
`routes/`). Tes baru: `tests/laporan.rs` `8 passed` dan `tests/riwayat.rs`
`6 passed`.

## Langkah 9 — Pemeriksaan wajib dan commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git commit -m "Tahap 6: riwayat, pembatalan, dan laporan"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-6` seperti di Langkah 10 bab B1.

<!-- cocokkan: tahap-6 -->

## Kesalahan umum

- **`mismatched types: expected i64, found BigDecimal`** atau error decode
  `NUMERIC`: tambahkan `::BIGINT` pada `SUM(...)`.
- **Transaksi pukul 00.30 masuk laporan kemarin**: pengelompokan memakai
  `dibuat_pada::date` (UTC). Pakai `(dibuat_pada AT TIME ZONE $3)::date`.
- **Grafik kosong menyebabkan panic `attempt to divide by zero`**: gunakan
  `checked_div`, bukan `/`.
- **Laporan menghitung transaksi yang dibatalkan**: setiap query wajib memuat
  `status = 'selesai'`. Tes dengan satu transaksi batal mencegah kesalahan ini
  terulang.
- **``the trait `Borrow<DateTime<Tz>>` is not implemented for `&&DateTime<Tz>` ``**:
  nilai dari `if let Some(w) = ...` adalah referensi; tulis `{{ (*w)|tanggal }}`.

## Latihan pengembangan

Tambahkan kolom **Rata-rata** (omzet ÷ jumlah transaksi) di tabel per hari.

Petunjuk:

1. Tambahkan method `PenjualanHarian::rata_rata(&self) -> i64` yang mengembalikan
   0 jika `jumlah_transaksi` 0, memakai `checked_div` dan `unwrap_or(0)`.
2. Tampilkan `{{ h.rata_rata()|rupiah }}` di `laporan/penjualan.html`.
3. Unit test di `src/models/laporan.rs`:

```rust
#[test]
fn rata_rata_harian() {
    let h = PenjualanHarian {
        tanggal: waktu::parse_tanggal("2026-12-04").unwrap(),
        omzet: 29_000,
        jumlah_transaksi: 2,
        laba_kotor: 5_000,
    };
    assert_eq!(h.rata_rata(), 14_500);
    let kosong = PenjualanHarian { omzet: 0, jumlah_transaksi: 0, ..h };
    assert_eq!(kosong.rata_rata(), 0);
}
```

## Titik periksa

```bash
git diff tahap-5 tahap-6 --stat
git diff tahap-5 tahap-6 -- src/services/laporan.rs src/services/transaksi.rs
```
