# B5 — Layar kasir dan transaksi (tag `tahap-5`)

Ini tahap inti aplikasi: kasir mencari atau men-scan barang, mengisi keranjang,
menerima pembayaran, lalu mencetak struk. Di sisi Rust, kita menulis fungsi
terpenting di seluruh proyek: `services::transaksi::bayar`.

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

## Cara 1: mencoba hasil akhirnya dari tag

```bash
git checkout tahap-5
cargo run
```

1. Buka **Kasir**. Ketik "air"; hasil muncul tanpa Enter. Klik **+**.
2. Ketik `8990000000011` lalu Enter: produk langsung masuk keranjang.
3. Klik **Uang pas** atau **20.000**; kembalian dihitung ulang.
4. Tekan **F9**: halaman pindah ke struk. Klik **Cetak**.

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B4](B04-stok.md). Untuk
mulai dari bab ini saja, ikuti petunjuk "Cara 2" di [B2](B02-login.md) dengan
tag `tahap-4`. Tahap ini tidak menambah dependency.

## Langkah 1 — Migrasi tabel transaksi dan keranjang

**Buat `migrations/0004_transaksi.sql`:**

<!-- berkas: migrations/0004_transaksi.sql dari tahap-5 -->
```sql
-- Keranjang per kasir, transaksi penjualan, dan item transaksi.
CREATE TABLE keranjang_item (
    pengguna_id      BIGINT NOT NULL REFERENCES pengguna (id) ON DELETE CASCADE,
    produk_id        BIGINT NOT NULL REFERENCES produk (id) ON DELETE CASCADE,
    jumlah           INTEGER NOT NULL CHECK (jumlah > 0),
    ditambahkan_pada TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (pengguna_id, produk_id)
);

CREATE TABLE transaksi (
    id              BIGSERIAL PRIMARY KEY,
    nomor           TEXT NOT NULL UNIQUE,   -- TRX-20261204-000123
    kasir_id        BIGINT NOT NULL REFERENCES pengguna (id),
    subtotal        BIGINT NOT NULL CHECK (subtotal >= 0),
    diskon          BIGINT NOT NULL DEFAULT 0 CHECK (diskon >= 0),
    total           BIGINT NOT NULL,
    metode_bayar    TEXT NOT NULL CHECK (metode_bayar IN ('tunai', 'qris', 'transfer', 'debit')),
    dibayar         BIGINT NOT NULL,
    kembalian       BIGINT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'selesai' CHECK (status IN ('selesai', 'batal')),
    alasan_batal    TEXT,
    dibatalkan_oleh BIGINT REFERENCES pengguna (id),
    dibatalkan_pada TIMESTAMPTZ,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT cek_total CHECK (diskon <= subtotal AND total = subtotal - diskon),
    CONSTRAINT cek_bayar CHECK (dibayar >= total AND kembalian = dibayar - total),
    CONSTRAINT cek_batal CHECK (
        status = 'selesai'
        OR (alasan_batal IS NOT NULL AND dibatalkan_oleh IS NOT NULL AND dibatalkan_pada IS NOT NULL)
    )
);

CREATE INDEX idx_transaksi_waktu ON transaksi (dibuat_pada);
CREATE INDEX idx_transaksi_kasir ON transaksi (kasir_id, dibuat_pada);

CREATE TABLE transaksi_item (
    id                BIGSERIAL PRIMARY KEY,
    transaksi_id      BIGINT NOT NULL REFERENCES transaksi (id),
    produk_id         BIGINT NOT NULL REFERENCES produk (id),
    nama_produk       TEXT NOT NULL,       -- salinan saat transaksi
    harga_satuan      BIGINT NOT NULL CHECK (harga_satuan > 0),
    harga_beli_satuan BIGINT NOT NULL CHECK (harga_beli_satuan >= 0),
    jumlah            INTEGER NOT NULL CHECK (jumlah > 0),
    subtotal          BIGINT NOT NULL,
    CONSTRAINT cek_subtotal_item CHECK (subtotal = harga_satuan * jumlah)
);

CREATE INDEX idx_item_transaksi ON transaksi_item (transaksi_id);
CREATE INDEX idx_item_produk ON transaksi_item (produk_id);

ALTER TABLE mutasi_stok
    ADD CONSTRAINT fk_mutasi_transaksi FOREIGN KEY (transaksi_id) REFERENCES transaksi (id);
```
<!-- /berkas -->

- Constraint mengulang aturan bisnis di database: `cek_total`
  (`total = subtotal - diskon`), `cek_bayar` (`kembalian = dibayar - total`), dan
  `cek_subtotal_item`. Jika ada bug di Rust yang menghitung salah, database
  menolak, jadi angka yang salah tidak pernah tersimpan.
- `transaksi_item` menyimpan **salinan** `nama_produk`, `harga_satuan`, dan
  `harga_beli_satuan`. Jika pemilik menaikkan harga besok, struk dan laporan
  kemarin tetap memakai harga lama.
- `keranjang_item` menyimpan keranjang setiap kasir di database, jadi keranjang
  tetap utuh walaupun halaman di-refresh.
- Foreign key `mutasi_stok.transaksi_id` yang belum ada di migrasi 0003
  ditambahkan di sini lewat `ALTER TABLE`, karena tabel `transaksi` baru ada
  sekarang.

## Langkah 2 — Model transaksi dan keranjang

**Ganti isi `src/models/mod.rs`:**

<!-- beda: src/models/mod.rs tahap-4..tahap-5 -->
```diff
@@ -1,9 +1,11 @@
 //! Struct data dan enum yang dipakai lapisan `routes` dan `services`.
 
+pub mod keranjang;
 pub mod pengaturan;
 pub mod pengguna;
 pub mod produk;
 pub mod stok;
+pub mod transaksi;
 
 /// Jumlah baris per halaman untuk daftar panjang.
 pub const BARIS_PER_HALAMAN: i64 = 50;
@@ -15,6 +17,9 @@ pub const MAKS_HARGA: i64 = 1_000_000_000;
 /// Batas atas stok dan jumlah item dalam satu kali input.
 pub const MAKS_STOK: i32 = 1_000_000;
 
+/// Batas atas nominal diskon dan uang dibayar (Rp1 triliun).
+pub const MAKS_NOMINAL: i64 = 1_000_000_000_000;
+
 /// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
 #[derive(Debug, thiserror::Error)]
 #[error("nilai tidak dikenal: {0}")]
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/models/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/models/mod.rs dari tahap-5 -->
```rust
//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod keranjang;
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

**Buat `src/models/transaksi.rs`:**

<!-- berkas: src/models/transaksi.rs dari tahap-5 -->
```rust
//! Transaksi penjualan, itemnya, serta enum metode bayar dan status.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::NilaiTidakDikenal;

/// Cara pelanggan membayar. Disimpan sebagai `TEXT` di `transaksi.metode_bayar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetodeBayar {
    Tunai,
    Qris,
    Transfer,
    Debit,
}

impl MetodeBayar {
    /// Semua varian, untuk pilihan di layar kasir dan filter laporan.
    pub const SEMUA: [MetodeBayar; 4] = [
        MetodeBayar::Tunai,
        MetodeBayar::Qris,
        MetodeBayar::Transfer,
        MetodeBayar::Debit,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            MetodeBayar::Tunai => "tunai",
            MetodeBayar::Qris => "qris",
            MetodeBayar::Transfer => "transfer",
            MetodeBayar::Debit => "debit",
        }
    }
}

impl fmt::Display for MetodeBayar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            MetodeBayar::Tunai => "Tunai",
            MetodeBayar::Qris => "QRIS",
            MetodeBayar::Transfer => "Transfer",
            MetodeBayar::Debit => "Debit",
        };
        f.write_str(label)
    }
}

impl FromStr for MetodeBayar {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        MetodeBayar::SEMUA
            .into_iter()
            .find(|metode| metode.as_str() == teks)
            .ok_or_else(|| NilaiTidakDikenal(teks.to_string()))
    }
}

impl TryFrom<String> for MetodeBayar {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Status transaksi. Transaksi tidak pernah dihapus; pembatalan mengubah status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTransaksi {
    Selesai,
    Batal,
}

impl StatusTransaksi {
    pub const SEMUA: [StatusTransaksi; 2] = [StatusTransaksi::Selesai, StatusTransaksi::Batal];

    pub fn as_str(&self) -> &'static str {
        match self {
            StatusTransaksi::Selesai => "selesai",
            StatusTransaksi::Batal => "batal",
        }
    }
}

impl fmt::Display for StatusTransaksi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            StatusTransaksi::Selesai => "Selesai",
            StatusTransaksi::Batal => "Dibatalkan",
        };
        f.write_str(label)
    }
}

impl FromStr for StatusTransaksi {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        StatusTransaksi::SEMUA
            .into_iter()
            .find(|status| status.as_str() == teks)
            .ok_or_else(|| NilaiTidakDikenal(teks.to_string()))
    }
}

impl TryFrom<String> for StatusTransaksi {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Satu transaksi penjualan, lengkap dengan nama kasir dan pembatalnya.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Transaksi {
    pub id: i64,
    pub nomor: String,
    pub kasir_id: i64,
    pub nama_kasir: String,
    pub subtotal: i64,
    pub diskon: i64,
    pub total: i64,
    #[sqlx(try_from = "String")]
    pub metode_bayar: MetodeBayar,
    pub dibayar: i64,
    pub kembalian: i64,
    #[sqlx(try_from = "String")]
    pub status: StatusTransaksi,
    pub alasan_batal: Option<String>,
    pub dibatalkan_oleh: Option<i64>,
    pub nama_pembatal: Option<String>,
    pub dibatalkan_pada: Option<DateTime<Utc>>,
    pub dibuat_pada: DateTime<Utc>,
}

impl Transaksi {
    pub fn batal(&self) -> bool {
        self.status == StatusTransaksi::Batal
    }

    pub fn tunai(&self) -> bool {
        self.metode_bayar == MetodeBayar::Tunai
    }
}

/// Satu baris barang dalam transaksi. Nama dan harga adalah salinan saat
/// transaksi dibuat, jadi tidak berubah walaupun produknya diubah kemudian.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TransaksiItem {
    pub id: i64,
    pub transaksi_id: i64,
    pub produk_id: i64,
    pub nama_produk: String,
    pub harga_satuan: i64,
    pub harga_beli_satuan: i64,
    pub jumlah: i32,
    pub subtotal: i64,
}

/// Format nomor transaksi: `TRX-YYYYMMDD-NNNNNN`, dengan tanggal di zona toko
/// dan id transaksi minimal 6 digit.
pub fn format_nomor(id: i64, tanggal: chrono::NaiveDate) -> String {
    format!("TRX-{}-{id:06}", tanggal.format("%Y%m%d"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn enum_bolak_balik_dari_teks() {
        for metode in MetodeBayar::SEMUA {
            assert_eq!(metode.as_str().parse::<MetodeBayar>().unwrap(), metode);
        }
        for status in StatusTransaksi::SEMUA {
            assert_eq!(status.as_str().parse::<StatusTransaksi>().unwrap(), status);
        }
        assert!("kartu".parse::<MetodeBayar>().is_err());
        assert_eq!(MetodeBayar::Qris.to_string(), "QRIS");
    }

    #[test]
    fn nomor_transaksi_enam_digit() {
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        assert_eq!(format_nomor(123, tanggal), "TRX-20261204-000123");
        assert_eq!(format_nomor(1_234_567, tanggal), "TRX-20261204-1234567");
    }
}
```
<!-- /berkas -->

- `MetodeBayar` dan `StatusTransaksi` mengikuti pola enum-teks yang sama dengan
  `Peran` dan `JenisMutasi`.
- `format_nomor(id, tanggal)` membuat nomor seperti `TRX-20261204-000042`.
  `{id:06}` menulis id dengan lebar enam digit, diisi nol di depan.

**Buat `src/models/keranjang.rs`:**

<!-- berkas: src/models/keranjang.rs dari tahap-5 -->
```rust
//! Isi keranjang belanja kasir.

/// Satu produk di keranjang, dengan data produk saat ini (harga terkini).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ItemKeranjang {
    pub produk_id: i64,
    pub nama: String,
    pub satuan: String,
    pub harga_jual: i64,
    pub stok: i32,
    pub aktif: bool,
    pub jumlah: i32,
}

/// Item keranjang beserta subtotalnya (harga × jumlah) yang sudah dihitung.
#[derive(Debug, Clone)]
pub struct BarisKeranjang {
    pub item: ItemKeranjang,
    pub subtotal: i64,
}

/// Seluruh isi keranjang seorang kasir.
#[derive(Debug, Clone, Default)]
pub struct Keranjang {
    pub baris: Vec<BarisKeranjang>,
    pub subtotal: i64,
}

impl Keranjang {
    pub fn kosong(&self) -> bool {
        self.baris.is_empty()
    }

    /// Jumlah seluruh barang (bukan jumlah jenis produk).
    pub fn jumlah_barang(&self) -> i64 {
        self.baris.iter().map(|b| i64::from(b.item.jumlah)).sum()
    }
}
```
<!-- /berkas -->

`Keranjang` berisi baris-baris beserta subtotalnya yang sudah dihitung, sehingga
template tinggal menampilkan.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `31 passed`.

## Langkah 3 — Keranjang, pembayaran, dan pengaturan toko di service

**Ganti isi `src/services/produk.rs`:** tambahkan tiga fungsi untuk layar kasir.

<!-- beda: src/services/produk.rs tahap-4..tahap-5 -->
```diff
@@ -123,6 +123,35 @@ pub async fn cari(
     Ok(Halaman::dari_baris(baris, hal))
 }
 
+/// Pencarian untuk layar kasir: hanya produk aktif, maksimal 20 hasil.
+pub async fn cari_untuk_kasir(db: &PgPool, kata: &str) -> Result<Vec<Produk>, AppError> {
+    let daftar = sqlx::query_as::<_, Produk>(
+        "SELECT p.*, k.nama AS nama_kategori
+         FROM produk p
+         LEFT JOIN kategori k ON k.id = p.kategori_id
+         WHERE p.aktif AND (p.nama ILIKE $1 OR p.barcode ILIKE $1)
+         ORDER BY p.nama, p.id
+         LIMIT 20",
+    )
+    .bind(pola_ilike(kata))
+    .fetch_all(db)
+    .await?;
+    Ok(daftar)
+}
+
+/// Id produk aktif yang barcode-nya sama persis dengan `barcode`.
+pub async fn cari_barcode_aktif(db: &PgPool, barcode: &str) -> Result<Option<i64>, AppError> {
+    let Some(barcode) = normalisasi_barcode(Some(barcode)) else {
+        return Ok(None);
+    };
+    let id = sqlx::query_scalar("SELECT id FROM produk WHERE barcode = $1 AND aktif")
+        .bind(barcode)
+        .fetch_optional(db)
+        .await?;
+    Ok(id)
+}
+
+/// Mengambil satu produk menurut id, termasuk yang nonaktif.
 pub async fn ambil(db: &PgPool, id: i64) -> Result<Produk, AppError> {
     sqlx::query_as::<_, Produk>(
         "SELECT p.*, k.nama AS nama_kategori
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/produk.rs</code> setelah diubah</summary>

<!-- berkas: src/services/produk.rs dari tahap-5 -->
```rust
//! Katalog produk dan kategori: cari, tambah, ubah, aktif/nonaktif.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::produk::{Kategori, Produk};
use crate::models::stok::JenisMutasi;
use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};
use crate::services::{adalah_pelanggaran_fk, adalah_pelanggaran_unik, stok};

/// Pilihan filter kategori di daftar produk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKategori {
    Semua,
    TanpaKategori,
    Id(i64),
}

/// Pilihan filter status di daftar produk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterStatus {
    Aktif,
    Nonaktif,
    Semua,
}

/// Kriteria pencarian produk.
#[derive(Debug, Clone)]
pub struct FilterProduk {
    /// Kata kunci untuk nama atau barcode; kosong berarti semua.
    pub kata: String,
    pub kategori: FilterKategori,
    pub status: FilterStatus,
}

/// Data produk yang sudah divalidasi, untuk tambah dan ubah.
#[derive(Debug, Clone)]
pub struct DataProduk {
    pub kategori_id: Option<i64>,
    pub barcode: Option<String>,
    pub nama: String,
    pub satuan: String,
    pub harga_jual: i64,
    pub harga_beli: i64,
    pub stok_minimum: i32,
}

/// Mengubah kata kunci menjadi pola `ILIKE '%kata%'`.
///
/// Karakter `%`, `_`, dan `\` punya arti khusus di `ILIKE`, jadi di-*escape*
/// agar dicari apa adanya. Nilai ini tetap dikirim sebagai parameter bind,
/// bukan dirangkai ke dalam teks SQL.
pub fn pola_ilike(kata: &str) -> String {
    let aman = kata
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{aman}%")
}

/// Barcode dipangkas spasinya; barcode kosong disimpan sebagai `NULL`.
pub fn normalisasi_barcode(barcode: Option<&str>) -> Option<String> {
    barcode
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(str::to_string)
}

/// Menerjemahkan pelanggaran constraint menjadi pesan ramah.
fn terjemahkan_error(error: sqlx::Error) -> AppError {
    if adalah_pelanggaran_unik(&error) {
        AppError::Konflik("Barcode sudah dipakai produk lain".to_string())
    } else if adalah_pelanggaran_fk(&error) {
        AppError::Validasi("Kategori tidak ditemukan".to_string())
    } else {
        AppError::Database(error)
    }
}

/// Mencari produk menurut filter, 50 baris per halaman, urut nama.
pub async fn cari(
    db: &PgPool,
    filter: &FilterProduk,
    hal: i64,
) -> Result<Halaman<Produk>, AppError> {
    // Filter opsional ditulis dengan pola `($1 IS NULL OR ...)`, sehingga SQL-nya
    // tetap satu teks statis dan semua nilai dikirim lewat parameter bind.
    let pola = (!filter.kata.trim().is_empty()).then(|| pola_ilike(&filter.kata));
    let (kategori_id, tanpa_kategori) = match filter.kategori {
        FilterKategori::Semua => (None, false),
        FilterKategori::TanpaKategori => (None, true),
        FilterKategori::Id(id) => (Some(id), false),
    };
    let aktif = match filter.status {
        FilterStatus::Aktif => Some(true),
        FilterStatus::Nonaktif => Some(false),
        FilterStatus::Semua => None,
    };

    // `p.*` mengambil semua kolom produk; `nama_kategori` berasal dari JOIN.
    // `sqlx::FromRow` mencocokkan kolom dengan field struct menurut namanya.
    let baris = sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE ($1::text IS NULL OR p.nama ILIKE $1 OR p.barcode ILIKE $1)
           AND ($2::bigint IS NULL OR p.kategori_id = $2)
           AND (NOT $3 OR p.kategori_id IS NULL)
           AND ($4::boolean IS NULL OR p.aktif = $4)
         ORDER BY p.nama, p.id
         LIMIT $5 OFFSET $6",
    )
    .bind(pola)
    .bind(kategori_id)
    .bind(tanpa_kategori)
    .bind(aktif)
    .bind(BARIS_PER_HALAMAN + 1)
    .bind(offset_halaman(hal))
    .fetch_all(db)
    .await?;

    Ok(Halaman::dari_baris(baris, hal))
}

/// Pencarian untuk layar kasir: hanya produk aktif, maksimal 20 hasil.
pub async fn cari_untuk_kasir(db: &PgPool, kata: &str) -> Result<Vec<Produk>, AppError> {
    let daftar = sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE p.aktif AND (p.nama ILIKE $1 OR p.barcode ILIKE $1)
         ORDER BY p.nama, p.id
         LIMIT 20",
    )
    .bind(pola_ilike(kata))
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Id produk aktif yang barcode-nya sama persis dengan `barcode`.
pub async fn cari_barcode_aktif(db: &PgPool, barcode: &str) -> Result<Option<i64>, AppError> {
    let Some(barcode) = normalisasi_barcode(Some(barcode)) else {
        return Ok(None);
    };
    let id = sqlx::query_scalar("SELECT id FROM produk WHERE barcode = $1 AND aktif")
        .bind(barcode)
        .fetch_optional(db)
        .await?;
    Ok(id)
}

/// Mengambil satu produk menurut id, termasuk yang nonaktif.
pub async fn ambil(db: &PgPool, id: i64) -> Result<Produk, AppError> {
    sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE p.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::TidakDitemukan)
}

/// Menambah produk. Stok awal lebih dari 0 dicatat sebagai mutasi `stok_awal`.
pub async fn buat(
    db: &PgPool,
    data: &DataProduk,
    stok_awal: i32,
    pengguna_id: i64,
) -> Result<i64, AppError> {
    let mut tx = db.begin().await?;

    // Produk dibuat dengan stok 0; stok awal masuk lewat `ubah_stok` agar
    // tercatat di mutasi seperti perubahan stok lainnya.
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO produk (kategori_id, barcode, nama, satuan, harga_jual, harga_beli, stok_minimum)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(data.kategori_id)
    .bind(normalisasi_barcode(data.barcode.as_deref()))
    .bind(&data.nama)
    .bind(&data.satuan)
    .bind(data.harga_jual)
    .bind(data.harga_beli)
    .bind(data.stok_minimum)
    .fetch_one(&mut *tx)
    .await
    .map_err(terjemahkan_error)?;

    if stok_awal > 0 {
        stok::ubah_stok(
            &mut tx,
            id,
            stok_awal,
            JenisMutasi::StokAwal,
            None,
            pengguna_id,
            "Stok awal",
        )
        .await?;
    }

    tx.commit().await?;
    Ok(id)
}

/// Mengubah data produk. Stok sengaja tidak ikut diubah (aturan 8.1).
pub async fn ubah(db: &PgPool, id: i64, data: &DataProduk) -> Result<(), AppError> {
    let hasil = sqlx::query(
        "UPDATE produk
         SET kategori_id = $1, barcode = $2, nama = $3, satuan = $4,
             harga_jual = $5, harga_beli = $6, stok_minimum = $7, diperbarui_pada = now()
         WHERE id = $8",
    )
    .bind(data.kategori_id)
    .bind(normalisasi_barcode(data.barcode.as_deref()))
    .bind(&data.nama)
    .bind(&data.satuan)
    .bind(data.harga_jual)
    .bind(data.harga_beli)
    .bind(data.stok_minimum)
    .bind(id)
    .execute(db)
    .await
    .map_err(terjemahkan_error)?;

    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    Ok(())
}

/// Mengaktifkan atau menonaktifkan produk. Produk tidak pernah dihapus permanen.
pub async fn atur_aktif(db: &PgPool, id: i64, aktif: bool) -> Result<Produk, AppError> {
    let hasil = sqlx::query("UPDATE produk SET aktif = $1, diperbarui_pada = now() WHERE id = $2")
        .bind(aktif)
        .bind(id)
        .execute(db)
        .await?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    ambil(db, id).await
}

// ---------------------------------------------------------------------------
// Kategori
// ---------------------------------------------------------------------------

/// Semua kategori urut nama, beserta jumlah produknya.
pub async fn daftar_kategori(db: &PgPool) -> Result<Vec<Kategori>, AppError> {
    let daftar = sqlx::query_as::<_, Kategori>(
        "SELECT k.id, k.nama, COUNT(p.id) AS jumlah_produk
         FROM kategori k
         LEFT JOIN produk p ON p.kategori_id = k.id
         GROUP BY k.id, k.nama
         ORDER BY k.nama",
    )
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

fn error_kategori(error: sqlx::Error) -> AppError {
    if adalah_pelanggaran_unik(&error) {
        AppError::Konflik("Kategori dengan nama itu sudah ada".to_string())
    } else {
        AppError::Database(error)
    }
}

pub async fn buat_kategori(db: &PgPool, nama: &str) -> Result<i64, AppError> {
    sqlx::query_scalar("INSERT INTO kategori (nama) VALUES ($1) RETURNING id")
        .bind(nama)
        .fetch_one(db)
        .await
        .map_err(error_kategori)
}

pub async fn ganti_nama_kategori(db: &PgPool, id: i64, nama: &str) -> Result<(), AppError> {
    let hasil = sqlx::query("UPDATE kategori SET nama = $1 WHERE id = $2")
        .bind(nama)
        .bind(id)
        .execute(db)
        .await
        .map_err(error_kategori)?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    Ok(())
}

/// Menghapus kategori. Produknya otomatis menjadi "Tanpa kategori" karena
/// foreign key `produk.kategori_id` memakai `ON DELETE SET NULL`.
pub async fn hapus_kategori(db: &PgPool, id: i64) -> Result<(), AppError> {
    let hasil = sqlx::query("DELETE FROM kategori WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pola_ilike_meng_escape_karakter_khusus() {
        assert_eq!(pola_ilike(" mi "), "%mi%");
        assert_eq!(pola_ilike("50%"), "%50\\%%");
        assert_eq!(pola_ilike("a_b"), "%a\\_b%");
    }

    #[test]
    fn barcode_kosong_menjadi_none() {
        assert_eq!(normalisasi_barcode(Some("  ")), None);
        assert_eq!(normalisasi_barcode(None), None);
        assert_eq!(
            normalisasi_barcode(Some(" 899123 ")),
            Some("899123".to_string())
        );
    }
}
```
<!-- /berkas -->

</details>

`cari_barcode_aktif` memakai **`let ... else`**:

```rust
// src/services/produk.rs
let Some(barcode) = normalisasi_barcode(Some(barcode)) else {
    return Ok(None);
};
```

Jika pola `Some(barcode)` cocok, variabel `barcode` bisa dipakai di sisa fungsi.
Jika tidak, blok `else` dijalankan, dan blok itu wajib keluar dari fungsi
(`return`). Hasilnya sama dengan `match`, tetapi alur utamanya tidak menjorok ke
kanan.

**Buat `src/services/keranjang.rs`:**

<!-- berkas: src/services/keranjang.rs dari tahap-5 -->
```rust
//! Keranjang belanja per kasir (tabel `keranjang_item`).
//!
//! Keranjang disimpan di database, bukan di cookie atau browser, sehingga tetap
//! utuh walaupun halaman di-refresh atau kasir logout. Harga selalu dibaca dari
//! produk saat ini; harga baru "dikunci" ketika transaksi dibuat.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::keranjang::{BarisKeranjang, ItemKeranjang, Keranjang};

fn total_terlalu_besar() -> AppError {
    AppError::Validasi("Total belanja terlalu besar".to_string())
}

/// Isi keranjang kasir beserta subtotal per item dan subtotal keseluruhan.
pub async fn isi(db: &PgPool, pengguna_id: i64) -> Result<Keranjang, AppError> {
    let daftar = sqlx::query_as::<_, ItemKeranjang>(
        "SELECT k.produk_id, p.nama, p.satuan, p.harga_jual, p.stok, p.aktif, k.jumlah
         FROM keranjang_item k
         JOIN produk p ON p.id = k.produk_id
         WHERE k.pengguna_id = $1
         ORDER BY k.ditambahkan_pada, k.produk_id",
    )
    .bind(pengguna_id)
    .fetch_all(db)
    .await?;

    let mut keranjang = Keranjang::default();
    for item in daftar {
        // checked_mul dan checked_add: overflow menjadi error, bukan angka salah.
        let subtotal = item
            .harga_jual
            .checked_mul(i64::from(item.jumlah))
            .ok_or_else(total_terlalu_besar)?;
        keranjang.subtotal = keranjang
            .subtotal
            .checked_add(subtotal)
            .ok_or_else(total_terlalu_besar)?;
        keranjang.baris.push(BarisKeranjang { item, subtotal });
    }
    Ok(keranjang)
}

/// Menambah produk ke keranjang. Jika produk sudah ada, jumlahnya ditambahkan.
///
/// Jumlah total di keranjang tidak boleh melebihi stok saat ini. Ini hanya
/// pemeriksaan awal agar kasir cepat tahu; pemeriksaan final ada di `bayar`.
pub async fn tambah(
    db: &PgPool,
    pengguna_id: i64,
    produk_id: i64,
    jumlah: i32,
) -> Result<(), AppError> {
    if jumlah <= 0 {
        return Err(AppError::Validasi("Jumlah harus lebih dari 0".to_string()));
    }

    let (nama, stok, aktif): (String, i32, bool) =
        sqlx::query_as("SELECT nama, stok, aktif FROM produk WHERE id = $1")
            .bind(produk_id)
            .fetch_optional(db)
            .await?
            .ok_or(AppError::TidakDitemukan)?;
    if !aktif {
        return Err(AppError::Validasi(format!(
            "{nama} sudah tidak dijual (nonaktif)"
        )));
    }

    let sudah_ada: i32 = sqlx::query_scalar(
        "SELECT jumlah FROM keranjang_item WHERE pengguna_id = $1 AND produk_id = $2",
    )
    .bind(pengguna_id)
    .bind(produk_id)
    .fetch_optional(db)
    .await?
    .unwrap_or(0);
    let jumlah_baru = sudah_ada
        .checked_add(jumlah)
        .ok_or_else(|| AppError::Validasi("Jumlah terlalu besar".to_string()))?;
    if jumlah_baru > stok {
        return Err(AppError::Validasi(format!("Stok tersisa {stok} ({nama})")));
    }

    sqlx::query(
        "INSERT INTO keranjang_item (pengguna_id, produk_id, jumlah)
         VALUES ($1, $2, $3)
         ON CONFLICT (pengguna_id, produk_id)
         DO UPDATE SET jumlah = keranjang_item.jumlah + EXCLUDED.jumlah",
    )
    .bind(pengguna_id)
    .bind(produk_id)
    .bind(jumlah)
    .execute(db)
    .await?;
    Ok(())
}

/// Mengganti jumlah item di keranjang; 0 berarti menghapus item.
///
/// Mengurangi jumlah selalu boleh, walaupun stok sudah turun di bawah jumlah
/// di keranjang, agar kasir bisa menyesuaikan keranjangnya. Menambah jumlah
/// diperiksa terhadap stok dan status aktif produk.
pub async fn ubah_jumlah(
    db: &PgPool,
    pengguna_id: i64,
    produk_id: i64,
    jumlah: i32,
) -> Result<(), AppError> {
    if jumlah < 0 {
        return Err(AppError::Validasi("Jumlah tidak boleh negatif".to_string()));
    }
    if jumlah == 0 {
        sqlx::query("DELETE FROM keranjang_item WHERE pengguna_id = $1 AND produk_id = $2")
            .bind(pengguna_id)
            .bind(produk_id)
            .execute(db)
            .await?;
        return Ok(());
    }

    let (jumlah_lama, nama, stok, aktif): (i32, String, i32, bool) = sqlx::query_as(
        "SELECT k.jumlah, p.nama, p.stok, p.aktif
         FROM keranjang_item k
         JOIN produk p ON p.id = k.produk_id
         WHERE k.pengguna_id = $1 AND k.produk_id = $2",
    )
    .bind(pengguna_id)
    .bind(produk_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::Validasi("Produk ini tidak ada di keranjang".to_string()))?;

    if jumlah > jumlah_lama {
        if !aktif {
            return Err(AppError::Validasi(format!(
                "{nama} sudah tidak dijual (nonaktif)"
            )));
        }
        if jumlah > stok {
            return Err(AppError::Validasi(format!("Stok tersisa {stok} ({nama})")));
        }
    }

    sqlx::query("UPDATE keranjang_item SET jumlah = $3 WHERE pengguna_id = $1 AND produk_id = $2")
        .bind(pengguna_id)
        .bind(produk_id)
        .bind(jumlah)
        .execute(db)
        .await?;
    Ok(())
}

/// Menghapus seluruh isi keranjang kasir.
pub async fn kosongkan(db: &PgPool, pengguna_id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM keranjang_item WHERE pengguna_id = $1")
        .bind(pengguna_id)
        .execute(db)
        .await?;
    Ok(())
}
```
<!-- /berkas -->

`tambah` memakai satu perintah SQL untuk "tambah baru atau jumlahkan":

```rust
// src/services/keranjang.rs
"INSERT INTO keranjang_item (pengguna_id, produk_id, jumlah)
 VALUES ($1, $2, $3)
 ON CONFLICT (pengguna_id, produk_id)
 DO UPDATE SET jumlah = keranjang_item.jumlah + EXCLUDED.jumlah",
```

`EXCLUDED` adalah baris yang gagal disisipkan karena bentrok primary key. `isi`
menghitung subtotal dengan `checked_mul` dan `checked_add`; jika hasilnya
melewati batas `i64`, keranjang ditolak dengan pesan, bukan panic.

**Buat `src/services/transaksi.rs`:**

<!-- berkas: src/services/transaksi.rs dari tahap-5 -->
```rust
//! Pembayaran (checkout) dan pembacaan transaksi.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::stok::JenisMutasi;
use crate::models::transaksi::{MetodeBayar, Transaksi, TransaksiItem, format_nomor};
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

Ada tiga bagian penting di file ini.

**1. Fungsi murni `hitung_pembayaran`.** Fungsi ini tidak menyentuh database,
jadi dites dengan unit test biasa (lihat empat tes di bawah file). Ia dipakai di
dua tempat: `bayar` (aturan final) dan panel ringkasan di layar kasir (tampilan
langsung). Karena satu sumber, angka di layar tidak mungkin berbeda dari angka
yang tersimpan.

`match input.metode_bayar` menyebut ketiga metode non-tunai satu per satu, bukan
memakai `_`. Jika kelak ada metode baru, compiler memaksa kita memutuskan cara
menghitungnya.

**2. `bayar`: delapan langkah, satu transaksi database.** Kerangkanya:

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

Setiap `?` di antara `begin` dan `commit` bisa membuat fungsi kembali lebih awal.
Saat itu `tx` keluar dari scope dan di-*drop*; implementasi `Drop` milik sqlx
menjalankan `ROLLBACK`. Kita tidak menulis satu pun kode pembatalan, tetapi tidak
mungkin ada transaksi setengah jadi.

Langkah 1 adalah bagian paling halus. Query-nya diakhiri `ORDER BY p.id` dan
`FOR UPDATE`:

- `ORDER BY p.id` membuat semua kasir mengunci produk dalam urutan yang sama.
  Jika kasir A mengunci mi lalu air, sementara kasir B mengunci air lalu mi,
  keduanya bisa saling menunggu selamanya (*deadlock*).
- `FOR UPDATE` (tanpa `OF p`) ikut mengunci baris keranjang. Ini yang membuat
  klik ganda aman: request kedua menunggu sampai request pertama commit, lalu
  PostgreSQL membaca ulang baris yang dikunci dan mendapati baris keranjang sudah
  dihapus. Hasilnya "Keranjang masih kosong", bukan transaksi kedua.

Langkah 4 mengambil id sebelum `INSERT`, karena nomor transaksi memuat id:

```rust
// src/services/transaksi.rs
let id: i64 = sqlx::query_scalar("SELECT nextval('transaksi_id_seq')")
    .fetch_one(&mut *tx)
    .await?;
```

Tanggal di nomor diambil dari `waktu::hari_ini(sekarang, zona)`. `sekarang` dan
`zona` adalah parameter, jadi tes bisa memakai 3 Desember 17.30 UTC dan
memeriksa nomornya bertanggal `20261204`, karena di WIB sudah tanggal 4.

Langkah 5 dan 6 berjalan berdampingan dengan `zip`, yang memasangkan setiap item
dengan subtotalnya:

```rust
// src/services/transaksi.rs
for (item, nilai) in daftar.iter().zip(subtotal_item) {
```

**3. Lifetime pada `Transaction<'_, Postgres>`.** `bayar` memanggil
`stok::ubah_stok(&mut tx, ...)` dari Tahap 3. Tanda `'_` di tipe parameter
`ubah_stok` adalah lifetime: transaksi meminjam sebuah koneksi dari pool selama
transaksi hidup. Akibatnya, compiler menolak kode yang mencoba memakai `tx`
setelah `commit()`, karena `commit` mengambil `tx` *by value* (bab
[A10](A10-lifetime.md)).

**Ganti isi `src/services/pengaturan.rs`:** tambahkan `simpan`.

<!-- beda: src/services/pengaturan.rs tahap-4..tahap-5 -->
```diff
@@ -15,3 +15,31 @@ pub async fn ambil(db: &PgPool) -> Result<PengaturanToko, AppError> {
     .await?;
     Ok(pengaturan)
 }
+
+/// Data pengaturan yang sudah divalidasi.
+#[derive(Debug, Clone)]
+pub struct DataPengaturan {
+    pub nama_toko: String,
+    pub alamat: String,
+    pub telepon: String,
+    pub catatan_struk: String,
+    pub lebar_struk_mm: i16,
+}
+
+/// Menyimpan pengaturan toko.
+pub async fn simpan(db: &PgPool, data: &DataPengaturan) -> Result<(), AppError> {
+    sqlx::query(
+        "UPDATE pengaturan_toko
+         SET nama_toko = $1, alamat = $2, telepon = $3, catatan_struk = $4,
+             lebar_struk_mm = $5, diperbarui_pada = now()
+         WHERE id = 1",
+    )
+    .bind(&data.nama_toko)
+    .bind(&data.alamat)
+    .bind(&data.telepon)
+    .bind(&data.catatan_struk)
+    .bind(data.lebar_struk_mm)
+    .execute(db)
+    .await?;
+    Ok(())
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/pengaturan.rs</code> setelah diubah</summary>

<!-- berkas: src/services/pengaturan.rs dari tahap-5 -->
```rust
//! Membaca dan mengubah pengaturan toko.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;

/// Mengambil satu-satunya baris pengaturan toko.
pub async fn ambil(db: &PgPool) -> Result<PengaturanToko, AppError> {
    let pengaturan = sqlx::query_as::<_, PengaturanToko>(
        "SELECT nama_toko, alamat, telepon, catatan_struk, lebar_struk_mm, diperbarui_pada
         FROM pengaturan_toko WHERE id = 1",
    )
    .fetch_one(db)
    .await?;
    Ok(pengaturan)
}

/// Data pengaturan yang sudah divalidasi.
#[derive(Debug, Clone)]
pub struct DataPengaturan {
    pub nama_toko: String,
    pub alamat: String,
    pub telepon: String,
    pub catatan_struk: String,
    pub lebar_struk_mm: i16,
}

/// Menyimpan pengaturan toko.
pub async fn simpan(db: &PgPool, data: &DataPengaturan) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE pengaturan_toko
         SET nama_toko = $1, alamat = $2, telepon = $3, catatan_struk = $4,
             lebar_struk_mm = $5, diperbarui_pada = now()
         WHERE id = 1",
    )
    .bind(&data.nama_toko)
    .bind(&data.alamat)
    .bind(&data.telepon)
    .bind(&data.catatan_struk)
    .bind(data.lebar_struk_mm)
    .execute(db)
    .await?;
    Ok(())
}
```
<!-- /berkas -->

</details>

**Ganti isi `src/services/mod.rs`:**

<!-- beda: src/services/mod.rs tahap-4..tahap-5 -->
```diff
@@ -6,10 +6,12 @@
 use sqlx::PgPool;
 
 pub mod auth;
+pub mod keranjang;
 pub mod pengaturan;
 pub mod pengguna;
 pub mod produk;
 pub mod stok;
+pub mod transaksi;
 
 /// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
 pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/services/mod.rs dari tahap-5 -->
```rust
//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod auth;
pub mod keranjang;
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

Hasilnya `35 passed`: empat tes `hitung_pembayaran`.

## Langkah 4 — Halaman pengaturan toko

Struk butuh nama, alamat, dan telepon toko. Pemilik mengisinya di halaman
pengaturan.

**Buat `templates/pengaturan/form.html`** dan **`src/routes/pengaturan.rs`:**

<!-- berkas: templates/pengaturan/form.html dari tahap-5 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<hgroup>
  <h1>Pengaturan toko</h1>
  <p>Identitas toko ini tampil di bagian atas struk.</p>
</hgroup>
<form method="post" action="/pengaturan" class="form-sedang">
  {% call m::field("Nama toko", "nama_toko", form.nama_toko, error.untuk("nama_toko")) %}{% endcall %}
  {% call m::field("Alamat (opsional)", "alamat", form.alamat, error.untuk("alamat")) %}{% endcall %}
  {% call m::field("Telepon (opsional)", "telepon", form.telepon, error.untuk("telepon")) %}{% endcall %}
  {% call m::field("Catatan kaki struk (opsional)", "catatan_struk", form.catatan_struk, error.untuk("catatan_struk")) %}{% endcall %}
  <fieldset>
    <legend>Lebar kertas struk</legend>
    <label><input type="radio" name="lebar_struk_mm" value="58" {% if form.lebar_struk_mm == "58" %}checked{% endif %}> 58 mm</label>
    <label><input type="radio" name="lebar_struk_mm" value="80" {% if form.lebar_struk_mm == "80" %}checked{% endif %}> 80 mm</label>
    {% if let Some(pesan) = error.untuk("lebar_struk_mm") %}<small class="error-field">{{ pesan }}</small>{% endif %}
  </fieldset>
  <button type="submit">Simpan pengaturan</button>
</form>
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: src/routes/pengaturan.rs dari tahap-5 -->
```rust
//! Pengaturan toko (khusus pemilik): identitas toko dan lebar struk.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;
use crate::services;
use crate::services::pengaturan::DataPengaturan;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, render};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PengaturanForm {
    nama_toko: String,
    alamat: String,
    telepon: String,
    catatan_struk: String,
    lebar_struk_mm: String,
}

impl PengaturanForm {
    fn dari_pengaturan(p: &PengaturanToko) -> PengaturanForm {
        PengaturanForm {
            nama_toko: p.nama_toko.clone(),
            alamat: p.alamat.clone(),
            telepon: p.telepon.clone(),
            catatan_struk: p.catatan_struk.clone(),
            lebar_struk_mm: p.lebar_struk_mm.to_string(),
        }
    }

    fn validasi(&self) -> Result<DataPengaturan, Vec<ErrorField>> {
        let mut error = Vec::new();
        let nama_toko = validasi::teks_wajib(&self.nama_toko, 100)
            .map_err(|p| error.push(ErrorField::baru("nama_toko", p)))
            .ok();
        let alamat = validasi::teks_opsional(&self.alamat, 200)
            .map_err(|p| error.push(ErrorField::baru("alamat", p)))
            .ok();
        let telepon = validasi::teks_opsional(&self.telepon, 30)
            .map_err(|p| error.push(ErrorField::baru("telepon", p)))
            .ok();
        let catatan_struk = validasi::teks_opsional(&self.catatan_struk, 200)
            .map_err(|p| error.push(ErrorField::baru("catatan_struk", p)))
            .ok();
        let lebar_struk_mm = match self.lebar_struk_mm.trim() {
            "58" => Some(58),
            "80" => Some(80),
            _ => {
                error.push(ErrorField::baru("lebar_struk_mm", "Pilih 58 mm atau 80 mm"));
                None
            }
        };

        match (nama_toko, alamat, telepon, catatan_struk, lebar_struk_mm) {
            (Some(nama_toko), Some(alamat), Some(telepon), Some(catatan_struk), Some(lebar)) => {
                Ok(DataPengaturan {
                    nama_toko,
                    alamat,
                    telepon,
                    catatan_struk,
                    lebar_struk_mm: lebar,
                })
            }
            _ => Err(error),
        }
    }
}

#[derive(Template)]
#[template(path = "pengaturan/form.html")]
struct HalamanPengaturan {
    layout: Layout,
    form: PengaturanForm,
    error: ErrorForm,
}

/// `GET /pengaturan`
pub async fn form(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanPengaturan {
        layout: Layout::baru("Pengaturan toko", "pengaturan", &pemilik)
            .dengan_pesan(param.pesan.as_deref()),
        form: PengaturanForm::dari_pengaturan(&pengaturan),
        error: ErrorForm::default(),
    })
}

/// `POST /pengaturan`
pub async fn simpan(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<PengaturanForm>,
) -> Result<Response, AppError> {
    match form.validasi() {
        Ok(data) => {
            services::pengaturan::simpan(&state.db, &data).await?;
            Ok(Redirect::to("/pengaturan?pesan=pengaturan-disimpan").into_response())
        }
        Err(error) => {
            let html = render(&HalamanPengaturan {
                layout: Layout::baru("Pengaturan toko", "pengaturan", &pemilik),
                form,
                error: ErrorForm(error),
            })?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
        }
    }
}
```
<!-- /berkas -->

Pola form-nya sama dengan form pengguna dan produk: `PengaturanForm` berisi
`String`, `validasi()` menghasilkan `DataPengaturan` atau daftar error per field,
dan handler `simpan` merender ulang form jika ada error.

## Langkah 5 — Layar kasir

**Buat lima template kasir.** `layar.html` adalah halaman penuh; sisanya adalah
potongan yang dikirim sebagai jawaban request htmx.

**Ganti isi `templates/kasir/layar.html`** (versi sementara dari Tahap 2):

<!-- berkas: templates/kasir/layar.html dari tahap-5 -->
```html
{% extends "base.html" %}
{% block konten %}
<div class="layar-kasir">
  <section class="panel-kasir" aria-label="Cari produk">
    {#- Mengetik memicu pencarian langsung (GET). Enter mengirim form ke
        /kasir/scan (POST), karena scanner barcode mengetik kode lalu Enter. -#}
    <form id="form-scan" hx-post="/kasir/scan" hx-target="#hasil-cari" hx-swap="innerHTML" role="search">
      <input type="search" id="kotak-cari" name="q" value="{{ q }}"
             placeholder="Cari nama atau scan barcode (F2)" aria-label="Cari nama atau scan barcode"
             autocomplete="off" autofocus
             hx-get="/kasir/cari" hx-trigger="input changed delay:300ms"
             hx-target="#hasil-cari" hx-swap="innerHTML" hx-sync="closest form:drop"
             hx-indicator="#muat-cari">
    </form>
    <p id="muat-cari" class="htmx-indicator"><span aria-busy="true">Mencari…</span></p>
    <div id="hasil-cari">{% include "kasir/_hasil_cari.html" %}</div>
  </section>

  <section class="panel-kasir" aria-label="Keranjang dan pembayaran">
    {% include "kasir/_keranjang.html" %}

    {#- Form ini tidak pernah ditukar htmx, agar kursor tidak hilang saat kasir
        mengetik. Isinya dikirim lewat hx-include oleh ringkasan dan tombol Bayar. -#}
    <form id="form-bayar" autocomplete="off">
      <label for="input-diskon">Diskon (Rp)</label>
      <input type="text" id="input-diskon" name="diskon" inputmode="numeric" placeholder="0">

      <fieldset class="metode-bayar">
        <legend>Metode bayar</legend>
        {% for m in pilihan_metode %}
        <label><input type="radio" name="metode_bayar" value="{{ m.as_str() }}" {% if loop.first %}checked{% endif %}> {{ m }}</label>
        {% endfor %}
      </fieldset>

      <div class="khusus-tunai">
        <label for="input-dibayar">Uang dibayar (Rp)</label>
        <input type="text" id="input-dibayar" name="dibayar" inputmode="numeric" placeholder="0">
        <div class="nominal-cepat">
          <button type="button" class="secondary outline" data-nominal="pas">Uang pas</button>
          <button type="button" class="secondary outline" data-nominal="20000">20.000</button>
          <button type="button" class="secondary outline" data-nominal="50000">50.000</button>
          <button type="button" class="secondary outline" data-nominal="100000">100.000</button>
        </div>
      </div>
    </form>

    <div id="ringkasan" aria-live="polite"
         hx-post="/kasir/ringkasan" hx-include="#form-bayar" hx-swap="innerHTML"
         hx-trigger="load, keranjang-berubah from:body, input delay:300ms from:#form-bayar"></div>

    <button type="button" id="tombol-bayar"
            hx-post="/kasir/bayar" hx-include="#form-bayar" hx-disabled-elt="this"
            hx-target="#pesan-kasir" hx-swap="innerHTML">BAYAR (F9)</button>
  </section>
</div>
{% endblock %}
```
<!-- /berkas -->

**Buat `templates/kasir/_hasil_cari.html`**, `_keranjang.html`, `_ringkasan.html`,
dan `_pesan.html`:

<!-- berkas: templates/kasir/_hasil_cari.html dari tahap-5 -->
```html
{% if q.trim().is_empty() %}
<p><small>Ketik nama produk, atau scan barcode lalu tekan Enter.</small></p>
{% else if produk.is_empty() %}
<p>Tidak ada produk aktif yang cocok dengan "{{ q }}".</p>
{% else %}
<table class="rapat">
  <thead><tr><th>Produk</th><th class="angka">Harga</th><th class="angka">Stok</th><th></th></tr></thead>
  <tbody>
    {% for p in produk %}
    <tr>
      <td>
        {{ p.nama }}
        {% if let Some(barcode) = p.barcode %}<br><small>{{ barcode }}</small>{% endif %}
      </td>
      <td class="angka">{{ p.harga_jual|rupiah }}</td>
      <td class="angka">{{ p.stok }} {{ p.satuan }}</td>
      <td>
        <form hx-post="/kasir/keranjang" hx-target="#keranjang" hx-swap="outerHTML">
          <input type="hidden" name="produk_id" value="{{ p.id }}">
          <button type="submit" aria-label="Tambah {{ p.nama }} ke keranjang" {% if p.stok <= 0 %}disabled title="Stok habis"{% endif %}>+</button>
        </form>
      </td>
    </tr>
    {% endfor %}
  </tbody>
</table>
{% endif %}
```
<!-- /berkas -->

<!-- berkas: templates/kasir/_keranjang.html dari tahap-5 -->
```html
<div id="keranjang">
  {#- Pesan penolakan ditaruh di dalam #keranjang, jadi otomatis hilang saat
      keranjang berubah lagi. -#}
  <div id="pesan-kasir" aria-live="assertive"></div>
  <div class="aksi-baris">
    <h2>Keranjang</h2>
    {% if !keranjang.kosong() %}
    <button type="button" class="secondary outline"
            hx-post="/kasir/kosongkan" hx-target="#keranjang" hx-swap="outerHTML"
            hx-confirm="Kosongkan seluruh keranjang?">Kosongkan</button>
    {% endif %}
  </div>
  {% if keranjang.kosong() %}
  <p><small>Keranjang masih kosong.</small></p>
  {% else %}
  {% for b in keranjang.baris %}
  {#- Satu form per item. Tombol −, +, dan × mengirim nilai `jumlah` masing-masing. -#}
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
  {% endfor %}
  <p class="angka"><small>{{ keranjang.jumlah_barang() }} barang</small></p>
  {% endif %}
</div>
```
<!-- /berkas -->

<!-- berkas: templates/kasir/_ringkasan.html dari tahap-5 -->
```html
{#- Hanya angka hasil hitungan server. `data-total` dibaca tombol "Uang pas". -#}
<div class="ringkasan" data-total="{{ total }}">
  <span>Subtotal</span><span class="angka">{{ subtotal|rupiah }}</span>
  {% if diskon > 0 %}<span>Diskon</span><span class="angka">-{{ diskon|rupiah }}</span>{% endif %}
  <span class="total">TOTAL</span><span class="angka total">{{ total|rupiah }}</span>
  {% if tunai %}
  <span>Kembalian</span>
  <span class="angka">{% if let Some(k) = kembalian %}{{ (*k)|rupiah }}{% else %}–{% endif %}</span>
  {% endif %}
</div>
{% if let Some(c) = catatan %}<p class="catatan-ringkasan"><small>{{ c }}</small></p>{% endif %}
```
<!-- /berkas -->

<!-- berkas: templates/kasir/_pesan.html dari tahap-5 -->
```html
<p class="pesan pesan-gagal" role="alert">{{ teks }}</p>
```
<!-- /berkas -->

**Kotak cari punya dua perilaku.** Di `layar.html`, input `kotak-cari` berada di
dalam `form-scan`:

- Mengetik memicu `GET /kasir/cari` setelah jeda 300 ms
  (`hx-trigger="input changed delay:300ms"`), dan hasilnya tampil di
  `#hasil-cari`.
- Enter mengirim form ke `POST /kasir/scan`. Scanner barcode mengetik sangat
  cepat lalu menekan Enter, jadi Enter datang sebelum jeda selesai.
  `hx-sync="closest form:drop"` membuang pencarian yang tertunda jika scan masih
  berjalan.

**Panel ringkasan mendengarkan event.** `#ringkasan` memakai
`hx-trigger="load, keranjang-berubah from:body, input delay:300ms from:#form-bayar"`:
dihitung saat halaman dimuat, setiap kali keranjang berubah, dan setiap kali
kasir mengetik di form bayar.

**Satu form, tiga tombol.** Di `_keranjang.html`, setiap baris adalah satu form
dengan tombol −, +, dan ×. Tombol submit yang diklik ikut mengirim
`name=value`-nya, misalnya `jumlah=3`. Server hanya punya satu aturan, "ganti
jumlah menjadi N", dan 0 berarti hapus.

**Ganti seluruh isi `src/routes/kasir.rs`** (versi sementara dari Tahap 2):

<!-- berkas: src/routes/kasir.rs dari tahap-5 -->
```rust
//! Layar kasir: cari atau scan produk, kelola keranjang, dan bayar.
//!
//! Semua aksi di layar ini dikirim lewat htmx dan dibalas potongan HTML.
//! Aksi yang mengubah keranjang membalas `_keranjang.html` dengan header
//! `HX-Trigger: keranjang-berubah`, agar panel ringkasan ikut dihitung ulang.
//! Aksi yang ditolak (stok kurang, diskon salah) membalas `_pesan.html` ke
//! `#pesan-kasir` dengan status 200, karena htmx tidak menukar isi respons 4xx.

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::Deserialize;

use crate::error::AppError;
use crate::models::keranjang::Keranjang;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::Produk;
use crate::models::transaksi::MetodeBayar;
use crate::models::{MAKS_NOMINAL, MAKS_STOK};
use crate::services;
use crate::services::transaksi::{InputBayar, hitung_pembayaran};
use crate::state::AppState;
use crate::util::validasi;
use crate::views::{Layout, arahkan, filters, render};

// ---------------------------------------------------------------------------
// Template
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "kasir/layar.html")]
struct HalamanKasir {
    layout: Layout,
    q: String,
    produk: Vec<Produk>,
    keranjang: Keranjang,
    pilihan_metode: [MetodeBayar; 4],
}

#[derive(Template)]
#[template(path = "kasir/_hasil_cari.html")]
struct HasilCari {
    q: String,
    produk: Vec<Produk>,
}

#[derive(Template)]
#[template(path = "kasir/_keranjang.html")]
struct PanelKeranjang {
    keranjang: Keranjang,
}

#[derive(Template)]
#[template(path = "kasir/_ringkasan.html")]
struct PanelRingkasan {
    subtotal: i64,
    diskon: i64,
    total: i64,
    tunai: bool,
    /// `None` jika kembalian belum bisa dihitung (misalnya uang dibayar belum diisi).
    kembalian: Option<i64>,
    /// Petunjuk singkat jika isian pembayaran belum lengkap atau salah.
    catatan: Option<String>,
}

#[derive(Template)]
#[template(path = "kasir/_pesan.html")]
struct PesanKasir {
    teks: String,
}

// ---------------------------------------------------------------------------
// Bantuan respons
// ---------------------------------------------------------------------------

/// Keranjang terbaru, diarahkan ke `#keranjang`, plus pemicu hitung ulang ringkasan.
///
/// Header `HX-Retarget` dipakai karena respons scan semula ditujukan ke
/// `#hasil-cari`; untuk aksi lain header ini sama dengan target bawaannya.
async fn respons_keranjang(state: &AppState, pengguna_id: i64) -> Result<Response, AppError> {
    let keranjang = services::keranjang::isi(&state.db, pengguna_id).await?;
    let html = render(&PanelKeranjang { keranjang })?;
    let header = [
        ("HX-Retarget", "#keranjang"),
        ("HX-Reswap", "outerHTML"),
        ("HX-Trigger", "keranjang-berubah"),
    ];
    Ok((header, html).into_response())
}

/// Pesan penolakan untuk `#pesan-kasir`, dengan status 200 agar ditukar htmx.
fn respons_pesan(teks: impl Into<String>) -> Result<Response, AppError> {
    let html = render(&PesanKasir { teks: teks.into() })?;
    let header = [("HX-Retarget", "#pesan-kasir"), ("HX-Reswap", "innerHTML")];
    Ok((header, html).into_response())
}

/// Balasan setelah mencoba mengubah keranjang: keranjang terbaru jika berhasil,
/// atau pesan jika aturan bisnis menolaknya. Error lain diteruskan apa adanya.
async fn setelah_ubah(
    state: &AppState,
    pengguna_id: i64,
    hasil: Result<(), AppError>,
) -> Result<Response, AppError> {
    match hasil {
        Ok(()) => respons_keranjang(state, pengguna_id).await,
        Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => respons_pesan(pesan),
        Err(AppError::TidakDitemukan) => respons_pesan("Produk tidak ditemukan"),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Halaman dan pencarian
// ---------------------------------------------------------------------------

/// `GET /kasir`
pub async fn layar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
) -> Result<impl IntoResponse, AppError> {
    let keranjang = services::keranjang::isi(&state.db, pengguna.id).await?;
    render(&HalamanKasir {
        layout: Layout::baru("Kasir", "kasir", &pengguna),
        q: String::new(),
        produk: Vec::new(),
        keranjang,
        pilihan_metode: MetodeBayar::SEMUA,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct IsianCari {
    q: String,
}

/// Hasil pencarian produk aktif untuk `q`; kosong jika `q` kosong.
async fn hasil_cari(state: &AppState, q: String) -> Result<HasilCari, AppError> {
    let produk = if q.trim().is_empty() {
        Vec::new()
    } else {
        services::produk::cari_untuk_kasir(&state.db, &q).await?
    };
    Ok(HasilCari { q, produk })
}

/// `GET /kasir/cari?q=`: pencarian langsung saat kasir mengetik.
pub async fn cari(
    State(state): State<AppState>,
    _pengguna: PenggunaLogin,
    Query(isian): Query<IsianCari>,
) -> Result<impl IntoResponse, AppError> {
    render(&hasil_cari(&state, isian.q).await?)
}

/// `POST /kasir/scan`: Enter di kotak cari.
///
/// Scanner barcode mengetik kode lalu menekan Enter. Jika kodenya sama persis
/// dengan barcode produk aktif, produk itu langsung masuk keranjang. Jika
/// tidak, kasir mungkin mengetik nama, jadi tampilkan hasil pencarian.
pub async fn scan(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(isian): Form<IsianCari>,
) -> Result<Response, AppError> {
    if let Some(produk_id) = services::produk::cari_barcode_aktif(&state.db, &isian.q).await? {
        let hasil = services::keranjang::tambah(&state.db, pengguna.id, produk_id, 1).await;
        return setelah_ubah(&state, pengguna.id, hasil).await;
    }
    Ok(render(&hasil_cari(&state, isian.q).await?)?.into_response())
}

// ---------------------------------------------------------------------------
// Keranjang
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TambahForm {
    produk_id: String,
    jumlah: String,
}

/// `POST /kasir/keranjang`: tambah produk (bawaan 1 buah).
pub async fn tambah(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(form): Form<TambahForm>,
) -> Result<Response, AppError> {
    let Ok(produk_id) = form.produk_id.trim().parse::<i64>() else {
        return respons_pesan("Produk tidak dikenali");
    };
    let jumlah = if form.jumlah.trim().is_empty() {
        1
    } else {
        match validasi::bilangan(&form.jumlah, 1, MAKS_STOK) {
            Ok(jumlah) => jumlah,
            Err(pesan) => return respons_pesan(format!("Jumlah: {pesan}")),
        }
    };
    let hasil = services::keranjang::tambah(&state.db, pengguna.id, produk_id, jumlah).await;
    setelah_ubah(&state, pengguna.id, hasil).await
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct JumlahForm {
    jumlah: String,
}

/// `POST /kasir/keranjang/{produk_id}`: ganti jumlah; 0 menghapus item.
pub async fn ubah_jumlah(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Path(produk_id): Path<i64>,
    Form(form): Form<JumlahForm>,
) -> Result<Response, AppError> {
    let jumlah = match validasi::bilangan(&form.jumlah, 0, MAKS_STOK) {
        Ok(jumlah) => jumlah,
        Err(pesan) => return respons_pesan(format!("Jumlah: {pesan}")),
    };
    let hasil = services::keranjang::ubah_jumlah(&state.db, pengguna.id, produk_id, jumlah).await;
    setelah_ubah(&state, pengguna.id, hasil).await
}

/// `POST /kasir/kosongkan`
pub async fn kosongkan(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
) -> Result<Response, AppError> {
    services::keranjang::kosongkan(&state.db, pengguna.id).await?;
    respons_keranjang(&state, pengguna.id).await
}

// ---------------------------------------------------------------------------
// Ringkasan dan pembayaran
// ---------------------------------------------------------------------------

/// Isian `#form-bayar`: diskon, metode bayar, dan uang dibayar.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BayarForm {
    diskon: String,
    metode_bayar: String,
    dibayar: String,
}

impl BayarForm {
    /// Metode yang dipilih; isian kosong berarti tunai (pilihan bawaan).
    fn metode(&self) -> Result<MetodeBayar, String> {
        if self.metode_bayar.trim().is_empty() {
            return Ok(MetodeBayar::Tunai);
        }
        self.metode_bayar
            .trim()
            .parse::<MetodeBayar>()
            .map_err(|_| "Pilih metode bayar".to_string())
    }

    /// Mengubah isian teks menjadi angka. Diskon kosong berarti 0; uang
    /// dibayar kosong berarti belum diisi (`None`), dan hanya dibaca untuk tunai.
    fn baca(&self) -> Result<InputBayar, String> {
        let diskon = if self.diskon.trim().is_empty() {
            0
        } else {
            validasi::uang(&self.diskon, MAKS_NOMINAL).map_err(|p| format!("Diskon: {p}"))?
        };
        let metode_bayar = self.metode()?;
        let dibayar = if metode_bayar != MetodeBayar::Tunai || self.dibayar.trim().is_empty() {
            None
        } else {
            Some(validasi::uang(&self.dibayar, MAKS_NOMINAL).map_err(|p| format!("Dibayar: {p}"))?)
        };
        Ok(InputBayar {
            diskon,
            metode_bayar,
            dibayar,
        })
    }
}

/// `POST /kasir/ringkasan`: hitung ulang subtotal, total, dan kembalian.
///
/// Panel ini selalu tampil walaupun isian belum lengkap; masalahnya
/// ditampilkan sebagai catatan, bukan error.
pub async fn ringkasan(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(form): Form<BayarForm>,
) -> Result<impl IntoResponse, AppError> {
    let keranjang = services::keranjang::isi(&state.db, pengguna.id).await?;
    let subtotal = keranjang.subtotal;
    let tunai = form.metode() == Ok(MetodeBayar::Tunai);

    let panel = match form.baca() {
        Err(pesan) => PanelRingkasan {
            subtotal,
            diskon: 0,
            total: subtotal,
            tunai,
            kembalian: None,
            catatan: Some(pesan),
        },
        Ok(input) => match hitung_pembayaran(subtotal, &input) {
            Ok(hasil) => PanelRingkasan {
                subtotal,
                diskon: hasil.diskon,
                total: hasil.total,
                tunai,
                kembalian: Some(hasil.kembalian),
                catatan: None,
            },
            Err(AppError::Validasi(pesan)) => {
                // Tetap tampilkan total setelah diskon jika diskonnya sah.
                let diskon = if (0..=subtotal).contains(&input.diskon) {
                    input.diskon
                } else {
                    0
                };
                PanelRingkasan {
                    subtotal,
                    diskon,
                    total: subtotal - diskon,
                    tunai,
                    kembalian: None,
                    // Keranjang kosong tidak perlu petunjuk soal uang dibayar.
                    catatan: (!keranjang.kosong()).then_some(pesan),
                }
            }
            Err(e) => return Err(e),
        },
    };
    render(&panel)
}

/// `POST /kasir/bayar`: buat transaksi lalu pindah ke halaman struk.
pub async fn bayar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    headers: HeaderMap,
    Form(form): Form<BayarForm>,
) -> Result<Response, AppError> {
    let input = match form.baca() {
        Ok(input) => input,
        Err(pesan) => return respons_pesan(pesan),
    };
    let hasil = services::transaksi::bayar(
        &state.db,
        pengguna.id,
        &input,
        Utc::now(),
        state.config.zona_waktu,
    )
    .await;
    match hasil {
        Ok(id) => Ok(arahkan(&headers, &format!("/transaksi/{id}/struk"))),
        Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => respons_pesan(pesan),
        Err(e) => Err(e),
    }
}
```
<!-- /berkas -->

- **Handler scan memutuskan targetnya sendiri lewat header.** Jika barcode
  ditemukan, jawabannya keranjang baru dengan header `HX-Retarget: #keranjang`,
  `HX-Reswap: outerHTML`, dan `HX-Trigger: keranjang-berubah`. Server tidak perlu
  tahu bagian mana saja yang harus diperbarui; cukup mengumumkan bahwa keranjang
  berubah, dan panel ringkasan menghitung ulang sendiri.
- **Penolakan dibalas status 200.** htmx tidak menukar isi respons 4xx/5xx.
  Karena itu penolakan aturan bisnis (stok kurang, diskon salah) dibalas 200
  dengan target lain:

  ```rust
  // src/routes/kasir.rs
  fn respons_pesan(teks: impl Into<String>) -> Result<Response, AppError> {
  ```

  `impl Into<String>` membuat fungsi ini menerima `&str` maupun `String`, tanpa
  `.to_string()` di pemanggil. `#pesan-kasir` berada di dalam `#keranjang`, jadi
  pesan lama otomatis hilang saat keranjang berubah lagi.
- **`bayar`** memanggil `services::transaksi::bayar`, lalu memakai `arahkan` dari
  Tahap 3 untuk pindah ke halaman struk (`HX-Redirect` untuk request htmx).

**Ganti isi `static/app.js`:** cegah Enter di form bayar memuat ulang halaman.

<!-- beda: static/app.js tahap-4..tahap-5 -->
```diff
@@ -89,6 +89,14 @@
     }
   });
 
+  // #form-bayar tidak pernah dikirim sebagai form biasa; isinya dibawa oleh
+  // htmx lewat hx-include. Cegah Enter di field diskon/dibayar memuat ulang halaman.
+  document.addEventListener("submit", function (event) {
+    if (event.target.id === "form-bayar") {
+      event.preventDefault();
+    }
+  });
+
   document.addEventListener("DOMContentLoaded", function () {
     aturTampilanTunai();
     var cari = kotakCari();
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>static/app.js</code> setelah diubah</summary>

<!-- berkas: static/app.js dari tahap-5 -->
```javascript
// app.js: satu-satunya JavaScript buatan sendiri, tanpa library selain htmx.
//
// Tidak ada JavaScript inline di template (tanpa onclick, <script> inline,
// atau hx-on), supaya Content-Security-Policy ketat bisa dipasang.
(function () {
  "use strict";

  // ---------- Notifikasi saat request htmx gagal ----------

  function tampilkanNotifikasi(teks) {
    var wadah = document.getElementById("notifikasi");
    if (!wadah) {
      return;
    }
    var el = document.createElement("div");
    el.className = "notifikasi";
    el.setAttribute("role", "alert");
    el.textContent = teks; // textContent, bukan innerHTML, agar aman dari XSS
    wadah.appendChild(el);
    setTimeout(function () {
      el.remove();
    }, 6000);
  }

  document.addEventListener("htmx:responseError", function (event) {
    var xhr = event.detail.xhr;
    var teks = "Terjadi kesalahan.";
    if (xhr && xhr.responseText && xhr.responseText.length < 300 &&
        xhr.responseText.indexOf("<") === -1) {
      teks = xhr.responseText;
    }
    tampilkanNotifikasi(teks + " (kode " + (xhr ? xhr.status : "?") + ")");
  });

  document.addEventListener("htmx:sendError", function () {
    tampilkanNotifikasi("Tidak bisa terhubung ke server. Periksa koneksi lalu coba lagi.");
  });

  // ---------- Klik: tombol cetak dan nominal cepat ----------

  document.addEventListener("click", function (event) {
    var cetak = event.target.closest("[data-aksi='cetak']");
    if (cetak) {
      event.preventDefault();
      window.print();
      return;
    }

    var nominal = event.target.closest("[data-nominal]");
    if (nominal) {
      event.preventDefault();
      var dibayar = document.getElementById("input-dibayar");
      if (!dibayar) {
        return;
      }
      var nilai = nominal.getAttribute("data-nominal");
      if (nilai === "pas") {
        var ringkasan = document.querySelector("#ringkasan [data-total]");
        nilai = ringkasan ? ringkasan.getAttribute("data-total") : "";
      }
      dibayar.value = nilai;
      // Picu event input agar ringkasan dihitung ulang oleh htmx.
      dibayar.dispatchEvent(new Event("input", { bubbles: true }));
    }
  });

  // ---------- Layar kasir ----------

  function kotakCari() {
    return document.getElementById("kotak-cari");
  }

  // Field Dibayar dan tombol nominal cepat hanya tampil untuk metode tunai.
  function aturTampilanTunai() {
    var form = document.getElementById("form-bayar");
    if (!form) {
      return;
    }
    var terpilih = form.querySelector("input[name='metode_bayar']:checked");
    var tunai = !terpilih || terpilih.value === "tunai";
    form.querySelectorAll(".khusus-tunai").forEach(function (el) {
      el.hidden = !tunai;
    });
  }

  document.addEventListener("change", function (event) {
    if (event.target.name === "metode_bayar") {
      aturTampilanTunai();
    }
  });

  // #form-bayar tidak pernah dikirim sebagai form biasa; isinya dibawa oleh
  // htmx lewat hx-include. Cegah Enter di field diskon/dibayar memuat ulang halaman.
  document.addEventListener("submit", function (event) {
    if (event.target.id === "form-bayar") {
      event.preventDefault();
    }
  });

  document.addEventListener("DOMContentLoaded", function () {
    aturTampilanTunai();
    var cari = kotakCari();
    if (cari) {
      cari.focus();
    }
  });

  // Pintasan keyboard: F2 fokus ke kotak cari, F9 bayar, Esc kosongkan kotak cari.
  document.addEventListener("keydown", function (event) {
    var cari = kotakCari();
    if (!cari) {
      return; // bukan di layar kasir
    }
    if (event.key === "F2") {
      event.preventDefault();
      cari.focus();
      cari.select();
    } else if (event.key === "F9") {
      event.preventDefault();
      var bayar = document.getElementById("tombol-bayar");
      if (bayar && !bayar.disabled) {
        bayar.click();
      }
    } else if (event.key === "Escape") {
      cari.value = "";
      cari.focus();
      var hasil = document.getElementById("hasil-cari");
      if (hasil) {
        hasil.innerHTML = "";
      }
    }
  });

  // Setelah setiap swap htmx, fokus kembali ke kotak cari, kecuali kasir
  // sedang mengetik di form bayar (diskon atau dibayar).
  document.addEventListener("htmx:afterSwap", function (event) {
    var cari = kotakCari();
    if (!cari) {
      return;
    }
    var detail = event.detail;
    var asal = detail.requestConfig ? detail.requestConfig.elt : null;
    // Scan berhasil: respons diarahkan ke #keranjang, kosongkan kotak cari.
    if (asal && asal.id === "form-scan" && detail.target && detail.target.id === "keranjang") {
      cari.value = "";
      var hasil = document.getElementById("hasil-cari");
      if (hasil) {
        hasil.innerHTML = "";
      }
    }
    var formBayar = document.getElementById("form-bayar");
    if (formBayar && formBayar.contains(document.activeElement)) {
      return;
    }
    cari.focus();
  });
})();
```
<!-- /berkas -->

</details>

`#form-bayar` tidak pernah dikirim sebagai form biasa; isinya dibawa htmx lewat
`hx-include`. Bagian lain `app.js` yang ditulis di Tahap 1 kini mulai terpakai:
tombol nominal cepat (Uang pas, 20.000, dan seterusnya), menyembunyikan field
Dibayar untuk metode non-tunai, pintasan F2/F9/Esc, dan mengembalikan fokus ke
kotak cari setelah setiap perubahan.

**Ganti isi `static/app.css`:**

<!-- beda: static/app.css tahap-4..tahap-5 -->
```diff
@@ -46,8 +46,13 @@ td button, td [role="button"] { margin: 0; padding: 0.2rem 0.6rem; font-size: 0.
 }
 .panel-kasir { margin: 0; }
 #hasil-cari table { margin-bottom: 0; }
-.keranjang-item { display: grid; grid-template-columns: 1fr auto; gap: 0.25rem 0.5rem; padding: 0.5rem 0; border-bottom: 1px solid var(--pico-muted-border-color); }
+.keranjang-item { display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 0.25rem 0.75rem; padding: 0.5rem 0; margin: 0; border-bottom: 1px solid var(--pico-muted-border-color); }
 .keranjang-item .nama { grid-column: 1 / -1; }
+#keranjang h2 { margin: 0; font-size: 1.25rem; }
+#keranjang .aksi-baris { justify-content: space-between; }
+.metode-bayar { display: flex; flex-wrap: wrap; gap: 0 1.25rem; }
+.metode-bayar legend { width: 100%; }
+.catatan-ringkasan { color: var(--pico-muted-color); margin-bottom: 0.75rem; }
 .keranjang-item fieldset[role="group"] { margin: 0; width: auto; }
 .keranjang-item button { padding: 0.2rem 0.7rem; margin: 0; }
 .keranjang-item output { padding: 0.2rem 0.8rem; min-width: 3rem; text-align: center; }
```
<!-- /beda -->

<!-- berkas: static/app.css dari tahap-5 -->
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

## Langkah 6 — Struk

**Buat `static/struk.css`:**

<!-- berkas: static/struk.css dari tahap-5 -->
```css
/* struk.css: khusus halaman struk. Ukuran kertas diatur di driver printer;
   di sini hanya lebar konten (58 atau 80 mm) dan huruf monospace kecil. */

@page { margin: 0; }

* { box-sizing: border-box; }

body {
  margin: 0;
  font-family: "Courier New", Courier, monospace;
  font-size: 12px;
  line-height: 1.35;
  color: #000;
  background: #fff;
}

.struk { padding: 3mm; margin: 0 auto; }
.lebar-58 .struk { width: 58mm; }
.lebar-80 .struk { width: 80mm; font-size: 13px; }

.struk p { margin: 0; }
.struk hr { border: 0; border-top: 1px dashed #000; margin: 2mm 0; }
.tengah { text-align: center; }
.baris { display: flex; justify-content: space-between; gap: 2mm; }
.baris span:last-child { text-align: right; white-space: nowrap; }
.item { margin-bottom: 1mm; }
.total { font-weight: bold; font-size: 1.15em; }
.dibatalkan { text-align: center; font-weight: bold; margin: 2mm 0; }

/* Tombol di layar, tidak ikut dicetak. */
.aksi { display: flex; gap: 1rem; justify-content: center; align-items: center; margin: 1.5rem 0; font-family: system-ui, sans-serif; font-size: 1rem; }
.aksi button, .aksi a { padding: 0.6rem 1.2rem; border-radius: 0.4rem; border: 1px solid #1d4ed8; font-size: 1rem; cursor: pointer; }
.aksi button { background: #1d4ed8; color: #fff; }
.aksi a { color: #1d4ed8; text-decoration: none; }

@media print {
  .tidak-dicetak { display: none !important; }
  .struk { margin: 0; }
}
```
<!-- /berkas -->

**Buat `templates/transaksi/struk.html`:**

<!-- berkas: templates/transaksi/struk.html dari tahap-5 -->
```html
<!DOCTYPE html>
{#- Halaman struk berdiri sendiri (tanpa base.html) agar hasil cetaknya bersih. -#}
<html lang="id">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Struk {{ t.nomor }}</title>
  <link rel="stylesheet" href="/static/struk.css">
  <script src="/static/app.js" defer></script>
</head>
<body class="lebar-{{ toko.lebar_struk_mm }}">
  <main class="struk">
    <header class="tengah">
      <strong>{{ toko.nama_toko }}</strong>
      {% if !toko.alamat.is_empty() %}<br>{{ toko.alamat }}{% endif %}
      {% if !toko.telepon.is_empty() %}<br>Telp. {{ toko.telepon }}{% endif %}
    </header>

    {% if t.batal() %}
    <p class="dibatalkan">*** DIBATALKAN ***</p>
    {% endif %}

    <hr>
    <p>
      {{ t.nomor }}<br>
      {{ waktu|tanggal }}<br>
      Kasir: {{ t.nama_kasir }}
    </p>
    <hr>

    {% for i in item %}
    <div class="item">
      <div>{{ i.nama_produk }}</div>
      <div class="baris"><span>{{ i.jumlah }} x {{ i.harga_satuan|rupiah }}</span><span>{{ i.subtotal|rupiah }}</span></div>
    </div>
    {% endfor %}
    <hr>

    <div class="baris"><span>Subtotal</span><span>{{ t.subtotal|rupiah }}</span></div>
    {% if t.diskon > 0 %}
    <div class="baris"><span>Diskon</span><span>-{{ t.diskon|rupiah }}</span></div>
    {% endif %}
    <div class="baris total"><span>TOTAL</span><span>{{ t.total|rupiah }}</span></div>
    <div class="baris"><span>{{ t.metode_bayar }}</span><span>{{ t.dibayar|rupiah }}</span></div>
    {% if t.tunai() %}
    <div class="baris"><span>Kembalian</span><span>{{ t.kembalian|rupiah }}</span></div>
    {% endif %}
    <hr>

    {% if !toko.catatan_struk.is_empty() %}
    <p class="tengah">{{ toko.catatan_struk }}</p>
    {% endif %}
    {% if t.batal() %}
    <p class="dibatalkan">*** DIBATALKAN ***</p>
    {% endif %}
  </main>

  <nav class="aksi tidak-dicetak">
    <button type="button" data-aksi="cetak">Cetak</button>
    <a href="/kasir">Transaksi baru</a>
  </nav>
</body>
</html>
```
<!-- /berkas -->

Struk tidak memakai `base.html`, karena tidak butuh menu dan Pico CSS. CSS-nya
terpisah dengan `@page { margin: 0 }` dan lebar `58mm` atau `80mm` sesuai
pengaturan, dipilih lewat kelas `lebar-58` atau `lebar-80` di `<body>`.

**Buat `src/routes/transaksi.rs`:**

<!-- berkas: src/routes/transaksi.rs dari tahap-5 -->
```rust
//! Struk transaksi (Tahap 5); riwayat, detail, dan pembatalan menyusul di Tahap 6.

use askama::Template;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use chrono::DateTime;
use chrono_tz::Tz;

use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;
use crate::models::pengguna::PenggunaLogin;
use crate::models::transaksi::{Transaksi, TransaksiItem};
use crate::services;
use crate::state::AppState;
use crate::util::waktu;
use crate::views::{filters, render};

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

`services::transaksi::ambil` menerima `&PenggunaLogin`: kasir hanya boleh membuka
struk transaksinya sendiri, sedangkan pemilik boleh membuka semuanya. Transaksi
milik kasir lain dijawab `TidakDitemukan` (404), bukan 403, supaya kasir tidak
bisa menebak nomor transaksi mana saja yang ada.

## Langkah 7 — Router dan menu

**Ganti isi `src/routes/mod.rs`:**

<!-- beda: src/routes/mod.rs tahap-4..tahap-5 -->
```diff
@@ -19,9 +19,11 @@ pub mod beranda;
 pub mod dasbor;
 pub mod kasir;
 pub mod kategori;
+pub mod pengaturan;
 pub mod pengguna;
 pub mod produk;
 pub mod stok;
+pub mod transaksi;
 
 /// Isian form tombol aktif/nonaktif yang dipakai beberapa halaman.
 #[derive(serde::Deserialize)]
@@ -88,6 +90,19 @@ pub fn router(state: AppState) -> Router {
         )
         .route("/stok/mutasi", get(stok::riwayat))
         .route("/stok/menipis", get(stok::menipis))
+        // Tahap 5
+        .route("/kasir/cari", get(kasir::cari))
+        .route("/kasir/scan", post(kasir::scan))
+        .route("/kasir/keranjang", post(kasir::tambah))
+        .route("/kasir/keranjang/{produk_id}", post(kasir::ubah_jumlah))
+        .route("/kasir/kosongkan", post(kasir::kosongkan))
+        .route("/kasir/ringkasan", post(kasir::ringkasan))
+        .route("/kasir/bayar", post(kasir::bayar))
+        .route("/transaksi/{id}/struk", get(transaksi::struk))
+        .route(
+            "/pengaturan",
+            get(pengaturan::form).post(pengaturan::simpan),
+        )
         .fallback(error::tidak_ditemukan)
         // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
         // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/mod.rs dari tahap-5 -->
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

**Ganti isi `templates/komponen/nav.html`:** tambahkan menu Pengaturan.

<!-- beda: templates/komponen/nav.html tahap-4..tahap-5 -->
```diff
@@ -27,6 +27,7 @@
       {% endif %}
       {% if p.adalah_pemilik() %}
       <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
+      <li><a href="/pengaturan" {% if layout.menu == "pengaturan" %}aria-current="page"{% endif %}>Pengaturan</a></li>
       {% endif %}
     </ul>
     <ul>
```
<!-- /beda -->

<!-- berkas: templates/komponen/nav.html dari tahap-5 -->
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

**Periksa:**

```bash
cargo check
cargo run
```

<!-- uji: cargo build -->

Pastikan ada beberapa produk berstok (dari data demo di B3 atau dibuat sendiri),
lalu login sebagai kasir:

1. Buka **Kasir**. Ketik sebagian nama produk; hasil muncul tanpa Enter. Klik
   **+**.
2. Ketik barcode produk lain lalu tekan Enter: produk langsung masuk keranjang.
3. Klik + dan − di keranjang; subtotal dan total berubah.
4. Klik **Uang pas** atau isi uang dibayar; kembalian dihitung ulang.
5. Tekan **F9**: halaman pindah ke struk. Klik **Cetak**.
6. Sebagai pemilik, buka **Pengaturan**, ganti nama toko dan lebar struk, lalu
   buka struk tadi lagi.

## Langkah 8 — Tes

**Ganti isi `tests/common/mod.rs`:**

<!-- beda: tests/common/mod.rs tahap-4..tahap-5 -->
```diff
@@ -194,3 +194,32 @@ pub async fn total_mutasi(db: &PgPool, produk_id: i64) -> i64 {
     .await
     .unwrap()
 }
+
+/// Menambah produk ke keranjang kasir lewat service.
+pub async fn isi_keranjang(db: &PgPool, kasir_id: i64, produk_id: i64, jumlah: i32) {
+    kasir_umkm::services::keranjang::tambah(db, kasir_id, produk_id, jumlah)
+        .await
+        .unwrap();
+}
+
+/// Waktu tetap untuk tes: 3 Des 2026 17.30 UTC = 4 Des 2026 00.30 WIB.
+pub fn waktu_tes() -> chrono::DateTime<chrono::Utc> {
+    use chrono::TimeZone;
+    chrono::Utc
+        .with_ymd_and_hms(2026, 12, 3, 17, 30, 0)
+        .unwrap()
+}
+
+/// Isian pembayaran tunai tanpa diskon.
+pub fn bayar_tunai(dibayar: i64) -> kasir_umkm::services::transaksi::InputBayar {
+    kasir_umkm::services::transaksi::InputBayar {
+        diskon: 0,
+        metode_bayar: kasir_umkm::models::transaksi::MetodeBayar::Tunai,
+        dibayar: Some(dibayar),
+    }
+}
+
+/// Jumlah baris di sebuah tabel (nama tabel ditulis tetap di tes, bukan input).
+pub async fn hitung_baris(db: &PgPool, sql: &'static str) -> i64 {
+    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>tests/common/mod.rs</code> setelah diubah</summary>

<!-- berkas: tests/common/mod.rs dari tahap-5 -->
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
```
<!-- /berkas -->

</details>

`waktu_tes()` memberi waktu tetap "4 Des 2026 00.30 WIB" (3 Desember 17.30 UTC),
yang sengaja dipilih di dekat pergantian tanggal untuk menguji konversi zona
waktu.

**Buat `tests/transaksi.rs`:**

<!-- berkas: tests/transaksi.rs dari tahap-5 -->
```rust
//! Tes Tahap 5 (service): keranjang dan pembayaran.

mod common;

use chrono_tz::Asia::Jakarta;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::transaksi::MetodeBayar;
use kasir_umkm::services::transaksi::{self, InputBayar};
use kasir_umkm::services::{keranjang, produk, stok};
use sqlx::PgPool;

async fn siapkan(db: &PgPool) -> (i64, i64, i64) {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let mi = buat_produk(db, "Mi instan goreng", 3_500, 10, pemilik).await;
    let air = buat_produk(db, "Air mineral 600 ml", 4_000, 5, pemilik).await;
    isi_keranjang(db, kasir, mi, 2).await;
    isi_keranjang(db, kasir, air, 1).await;
    (kasir, mi, air)
}

// ---------------------------------------------------------------------------
// Keranjang
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn menambah_produk_yang_sama_menjumlahkan(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    isi_keranjang(&db, kasir, mi, 3).await;
    let isi = keranjang::isi(&db, kasir).await.unwrap();
    let baris = isi.baris.iter().find(|b| b.item.produk_id == mi).unwrap();
    assert_eq!(baris.item.jumlah, 5);
    assert_eq!(baris.subtotal, 17_500);
    assert_eq!(isi.subtotal, 21_500);
    assert_eq!(isi.jumlah_barang(), 6);
}

#[sqlx::test]
async fn jumlah_melebihi_stok_ditolak(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    let hasil = keranjang::tambah(&db, kasir, mi, 9).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.starts_with("Stok tersisa 10")));
    let hasil = keranjang::ubah_jumlah(&db, kasir, air, 6).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.starts_with("Stok tersisa 5")));

    // Jumlah di keranjang tidak berubah setelah penolakan.
    let isi = keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.jumlah_barang(), 3);
}

#[sqlx::test]
async fn ubah_jumlah_nol_menghapus_dan_mengurangi_selalu_boleh(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    keranjang::ubah_jumlah(&db, kasir, air, 0).await.unwrap();

    // Stok turun di bawah jumlah keranjang; mengurangi tetap boleh, menambah tidak.
    let pemilik: i64 = sqlx::query_scalar("SELECT id FROM pengguna WHERE username = 'pemilik'")
        .fetch_one(&db)
        .await
        .unwrap();
    isi_keranjang(&db, kasir, mi, 6).await; // keranjang: 8
    stok::sesuaikan_stok(&db, mi, 5, "Rusak", pemilik)
        .await
        .unwrap();
    keranjang::ubah_jumlah(&db, kasir, mi, 7).await.unwrap();
    assert!(keranjang::ubah_jumlah(&db, kasir, mi, 8).await.is_err());

    let isi = keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.baris.len(), 1);
    assert_eq!(isi.baris[0].item.jumlah, 7);

    keranjang::kosongkan(&db, kasir).await.unwrap();
    assert!(keranjang::isi(&db, kasir).await.unwrap().kosong());
}

#[sqlx::test]
async fn produk_nonaktif_tidak_bisa_ditambahkan(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    produk::atur_aktif(&db, mi, false).await.unwrap();
    let hasil = keranjang::tambah(&db, kasir, mi, 1).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
}

#[sqlx::test]
async fn keranjang_terpisah_per_kasir_dan_harga_selalu_terkini(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let kasir2 = buat_pengguna(&db, "kasir2", Peran::Kasir).await;
    assert!(keranjang::isi(&db, kasir2).await.unwrap().kosong());

    sqlx::query("UPDATE produk SET harga_jual = 4000 WHERE id = $1")
        .bind(mi)
        .execute(&db)
        .await
        .unwrap();
    let isi = keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.subtotal, 2 * 4_000 + 4_000);
}

// ---------------------------------------------------------------------------
// Pembayaran
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn checkout_berhasil(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    let id = transaksi::bayar(&db, kasir, &bayar_tunai(20_000), waktu_tes(), Jakarta)
        .await
        .unwrap();

    // Stok berkurang dan invarian tetap terjaga.
    assert_eq!(stok_produk(&db, mi).await, 8);
    assert_eq!(stok_produk(&db, air).await, 4);
    assert_eq!(total_mutasi(&db, mi).await, 8);

    // Mutasi penjualan tercatat dengan id transaksi.
    let mutasi: Vec<(i64, i32, Option<i64>)> = sqlx::query_as(
        "SELECT produk_id, jumlah, transaksi_id FROM mutasi_stok WHERE jenis = 'penjualan' ORDER BY produk_id",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(mutasi, vec![(mi, -2, Some(id)), (air, -1, Some(id))]);

    // Keranjang kosong.
    assert!(keranjang::isi(&db, kasir).await.unwrap().kosong());

    // Angka transaksi dan nomor dengan tanggal WIB (00.30 WIB tanggal 4).
    let pemilik = kasir_umkm::models::pengguna::PenggunaLogin {
        id: 0,
        username: "x".to_string(),
        nama: "x".to_string(),
        peran: Peran::Pemilik,
    };
    let t = transaksi::ambil(&db, id, &pemilik).await.unwrap();
    assert_eq!(t.nomor, format!("TRX-20261204-{id:06}"));
    assert_eq!((t.subtotal, t.diskon, t.total), (11_000, 0, 11_000));
    assert_eq!((t.dibayar, t.kembalian), (20_000, 9_000));
    assert_eq!(t.nama_kasir, "Nama kasir1");
    assert_eq!(t.dibuat_pada, waktu_tes());

    let item = transaksi::item(&db, id).await.unwrap();
    assert_eq!(item.len(), 2);
    assert_eq!(item[0].nama_produk, "Mi instan goreng");
    assert_eq!(
        (item[0].harga_satuan, item[0].harga_beli_satuan),
        (3_500, 2_800)
    );
    assert_eq!((item[0].jumlah, item[0].subtotal), (2, 7_000));
}

#[sqlx::test]
async fn harga_dikunci_saat_transaksi(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let id = transaksi::bayar(&db, kasir, &bayar_tunai(11_000), waktu_tes(), Jakarta)
        .await
        .unwrap();
    sqlx::query("UPDATE produk SET harga_jual = 9999, nama = 'Nama baru' WHERE id = $1")
        .bind(mi)
        .execute(&db)
        .await
        .unwrap();
    let item = transaksi::item(&db, id).await.unwrap();
    assert_eq!(item[0].nama_produk, "Mi instan goreng");
    assert_eq!(item[0].harga_satuan, 3_500);
}

#[sqlx::test]
async fn stok_kurang_membatalkan_seluruh_transaksi(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    // Stok air berkurang setelah masuk keranjang (misalnya dijual kasir lain).
    sqlx::query("UPDATE produk SET stok = 0 WHERE id = $1")
        .bind(air)
        .execute(&db)
        .await
        .unwrap();

    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(20_000), waktu_tes(), Jakarta).await;
    assert!(
        matches!(&hasil, Err(AppError::Konflik(p)) if p.contains("Air mineral 600 ml")),
        "{hasil:?}"
    );

    // Tidak ada transaksi, item, atau mutasi penjualan; stok mi tetap utuh.
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
    assert_eq!(
        hitung_baris(&db, "SELECT COUNT(*) FROM transaksi_item").await,
        0
    );
    assert_eq!(
        hitung_baris(
            &db,
            "SELECT COUNT(*) FROM mutasi_stok WHERE jenis = 'penjualan'"
        )
        .await,
        0
    );
    assert_eq!(stok_produk(&db, mi).await, 10);
    // Keranjang tetap ada agar kasir bisa memperbaikinya.
    assert_eq!(keranjang::isi(&db, kasir).await.unwrap().baris.len(), 2);
}

#[sqlx::test]
async fn diskon_melebihi_subtotal_ditolak(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let input = InputBayar {
        diskon: 11_001,
        metode_bayar: MetodeBayar::Qris,
        dibayar: None,
    };
    let hasil = transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.contains("Diskon")));
    assert_eq!(stok_produk(&db, mi).await, 10);
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
}

#[sqlx::test]
async fn pembayaran_tunai_kurang_ditolak(db: PgPool) {
    let (kasir, _, _) = siapkan(&db).await;
    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(10_999), waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p == "Uang dibayar kurang Rp1"));
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
}

#[sqlx::test]
async fn non_tunai_kembalian_nol(db: PgPool) {
    let (kasir, _, _) = siapkan(&db).await;
    let input = InputBayar {
        diskon: 1_000,
        metode_bayar: MetodeBayar::Transfer,
        dibayar: Some(50_000),
    };
    let id = transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta)
        .await
        .unwrap();
    let (total, dibayar, kembalian, metode): (i64, i64, i64, String) = sqlx::query_as(
        "SELECT total, dibayar, kembalian, metode_bayar FROM transaksi WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((total, dibayar, kembalian), (10_000, 10_000, 0));
    assert_eq!(metode, "transfer");
}

#[sqlx::test]
async fn produk_nonaktif_di_keranjang_ditolak(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    produk::atur_aktif(&db, mi, false).await.unwrap();
    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(20_000), waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.contains("Mi instan goreng")));
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
}

#[sqlx::test]
async fn keranjang_kosong_ditolak(db: PgPool) {
    let kasir = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(1_000), waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p == "Keranjang masih kosong"));
}

#[sqlx::test]
async fn dua_kasir_berebut_stok_terakhir(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kasir1 = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let kasir2 = buat_pengguna(&db, "kasir2", Peran::Kasir).await;
    let roti = buat_produk(&db, "Roti tawar", 16_000, 1, pemilik).await;
    isi_keranjang(&db, kasir1, roti, 1).await;
    isi_keranjang(&db, kasir2, roti, 1).await;

    // Kedua pembayaran berjalan bersamaan; hanya satu yang boleh berhasil.
    let input = bayar_tunai(20_000);
    let (a, b) = tokio::join!(
        transaksi::bayar(&db, kasir1, &input, waktu_tes(), Jakarta),
        transaksi::bayar(&db, kasir2, &input, waktu_tes(), Jakarta),
    );
    let berhasil = [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count();
    assert_eq!(berhasil, 1, "a={a:?} b={b:?}");
    assert_eq!(stok_produk(&db, roti).await, 0);
    assert_eq!(total_mutasi(&db, roti).await, 0);
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 1);
}

#[sqlx::test]
async fn klik_ganda_bayar_hanya_membuat_satu_transaksi(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let input = bayar_tunai(20_000);
    let (a, b) = tokio::join!(
        transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta),
        transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta),
    );
    assert!(a.is_ok() != b.is_ok(), "a={a:?} b={b:?}");
    let gagal = if a.is_err() { a } else { b };
    assert!(matches!(gagal, Err(AppError::Validasi(p)) if p == "Keranjang masih kosong"));
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 1);
    assert_eq!(stok_produk(&db, mi).await, 8);
}
```
<!-- /berkas -->

Dua tes paling penting:

- `stok_kurang_membatalkan_seluruh_transaksi`: keranjang berisi mi (stok cukup)
  dan air (stok kurang). Pembayaran gagal, dan stok mi tetap 10 walaupun mi
  diproses lebih dulu. Ini bukti rollback otomatis bekerja.
- `dua_kasir_berebut_stok_terakhir`: dua kasir membayar roti yang stoknya tinggal
  satu, pada saat yang sama.

  ```rust
  // tests/transaksi.rs
  assert_eq!(berhasil, 1, "a={a:?} b={b:?}");
  ```

  `tokio::join!` menjalankan kedua pembayaran bersamaan di satu task. Saat
  pembayaran pertama menunggu database, pembayaran kedua berjalan. Tepat satu
  yang boleh berhasil.

**Buat `tests/kasir.rs`:**

<!-- berkas: tests/kasir.rs dari tahap-5 -->
```rust
//! Tes Tahap 5 (HTTP): layar kasir, struk, dan pengaturan toko.

mod common;

use axum::http::StatusCode;
use common::*;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::transaksi;
use sqlx::PgPool;

#[sqlx::test]
async fn layar_kasir_menampilkan_keranjang_tersimpan(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Kopi sachet", 1_500, 10, kasir).await;
    isi_keranjang(&db, kasir, id, 3).await;

    let respons = kirim(&app, get_dengan("/kasir", &cookie)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("id=\"kotak-cari\""));
    assert!(respons.body.contains("id=\"form-bayar\""));
    assert!(respons.body.contains("Kopi sachet"));
    assert!(respons.body.contains("Rp4.500"));
}

#[sqlx::test]
async fn cari_hanya_produk_aktif_maksimal_20(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    for i in 0..25 {
        buat_produk(&db, &format!("Permen rasa {i:02}"), 500, 5, pemilik).await;
    }
    let nonaktif = buat_produk(&db, "Permen lama", 500, 5, pemilik).await;
    kasir_umkm::services::produk::atur_aktif(&db, nonaktif, false)
        .await
        .unwrap();
    buat_produk(&db, "Permen habis", 500, 0, pemilik).await;

    let respons = kirim(&app, htmx(get_dengan("/kasir/cari?q=permen", &cookie))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.body.matches("name=\"produk_id\"").count(), 20);
    assert!(!respons.body.contains("Permen lama"));
    // Produk stok 0 tetap tampil, tetapi tombolnya nonaktif.
    assert!(respons.body.contains("Permen habis"));
    assert!(respons.body.contains("disabled title=\"Stok habis\""));
}

#[sqlx::test]
async fn scan_barcode_cocok_masuk_keranjang(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let mut data = data_produk("Air mineral 600 ml", 4_000);
    data.barcode = Some("8990000000059".to_string());
    kasir_umkm::services::produk::buat(&db, &data, 10, kasir)
        .await
        .unwrap();

    let respons = kirim(
        &app,
        htmx(post_form("/kasir/scan", "q=8990000000059", Some(&cookie))),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#keranjang"));
    assert_eq!(respons.header("hx-reswap"), Some("outerHTML"));
    assert_eq!(respons.header("hx-trigger"), Some("keranjang-berubah"));
    assert!(respons.body.contains("id=\"keranjang\""));
    assert!(respons.body.contains("Air mineral 600 ml"));

    // Scan kedua menambah jumlah menjadi 2.
    kirim(
        &app,
        htmx(post_form("/kasir/scan", "q=8990000000059", Some(&cookie))),
    )
    .await;
    let isi = kasir_umkm::services::keranjang::isi(&db, kasir)
        .await
        .unwrap();
    assert_eq!(isi.baris[0].item.jumlah, 2);
}

#[sqlx::test]
async fn scan_tanpa_barcode_cocok_menampilkan_hasil_cari(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    buat_produk(&db, "Air mineral 600 ml", 4_000, 10, kasir).await;

    let respons = kirim(&app, htmx(post_form("/kasir/scan", "q=air", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), None);
    assert!(respons.body.contains("Air mineral 600 ml"));
    assert!(respons.body.contains("hx-post=\"/kasir/keranjang\""));
    assert!(
        kasir_umkm::services::keranjang::isi(&db, kasir)
            .await
            .unwrap()
            .kosong()
    );
}

#[sqlx::test]
async fn stok_kurang_dibalas_pesan_kasir_status_200(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Roti tawar", 16_000, 1, kasir).await;
    isi_keranjang(&db, kasir, id, 1).await;

    let body = format!("produk_id={id}");
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/keranjang", &body, Some(&cookie))),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-kasir"));
    assert!(respons.body.contains("Stok tersisa 1"));

    // Tombol × (jumlah 0) menghapus item.
    let uri = format!("/kasir/keranjang/{id}");
    let respons = kirim(&app, htmx(post_form(&uri, "jumlah=0", Some(&cookie)))).await;
    assert!(respons.body.contains("Keranjang masih kosong"));
}

#[sqlx::test]
async fn ringkasan_menghitung_total_dan_kembalian(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Mi instan goreng", 3_500, 10, kasir).await;
    isi_keranjang(&db, kasir, id, 3).await;

    let body = "diskon=500&metode_bayar=tunai&dibayar=20.000";
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/ringkasan", body, Some(&cookie))),
    )
    .await;
    assert!(respons.body.contains("data-total=\"10000\""));
    assert!(respons.body.contains("Rp10.500")); // subtotal
    assert!(respons.body.contains("Rp10.000")); // total & kembalian

    let body = "diskon=&metode_bayar=tunai&dibayar=5000";
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/ringkasan", body, Some(&cookie))),
    )
    .await;
    assert!(respons.body.contains("Uang dibayar kurang Rp5.500"));

    let body = "diskon=99999&metode_bayar=qris&dibayar=";
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/ringkasan", body, Some(&cookie))),
    )
    .await;
    assert!(
        respons
            .body
            .contains("Diskon tidak boleh melebihi subtotal")
    );
    assert!(!respons.body.contains("Kembalian"));
}

#[sqlx::test]
async fn bayar_lewat_htmx_diarahkan_ke_struk(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Mi instan goreng", 3_500, 10, kasir).await;
    isi_keranjang(&db, kasir, id, 2).await;

    // Gagal: uang kurang → pesan di #pesan-kasir, keranjang utuh.
    let body = "diskon=0&metode_bayar=tunai&dibayar=5000";
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", body, Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-kasir"));
    assert!(respons.body.contains("Uang dibayar kurang Rp2.000"));

    // Isian diskon tidak valid juga dibalas pesan.
    let body = "diskon=1,5&metode_bayar=tunai&dibayar=10000";
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", body, Some(&cookie)))).await;
    assert!(respons.body.contains("Diskon:"));

    // Berhasil.
    let body = "diskon=0&metode_bayar=tunai&dibayar=10.000";
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", body, Some(&cookie)))).await;
    let tujuan = respons.header("hx-redirect").unwrap().to_string();
    assert!(
        tujuan.starts_with("/transaksi/") && tujuan.ends_with("/struk"),
        "{tujuan}"
    );

    let struk = kirim(&app, get_dengan(&tujuan, &cookie)).await;
    assert_eq!(struk.status, StatusCode::OK);
    assert!(struk.body.contains("Toko Saya"));
    assert!(struk.body.contains("Mi instan goreng"));
    assert!(struk.body.contains("2 x Rp3.500"));
    assert!(struk.body.contains("Rp3.000")); // kembalian
    assert!(struk.body.contains("Kasir: Nama kasir1"));
    assert!(!struk.body.contains("DIBATALKAN"));
}

#[sqlx::test]
async fn struk_milik_kasir_lain_404(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir1, _) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let (_, cookie2) = masuk_sebagai(&db, &app, "kasir2", Peran::Kasir).await;
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Kopi sachet", 1_500, 10, kasir1).await;
    isi_keranjang(&db, kasir1, id, 1).await;
    let trx = transaksi::bayar(
        &db,
        kasir1,
        &bayar_tunai(1_500),
        waktu_tes(),
        chrono_tz::Asia::Jakarta,
    )
    .await
    .unwrap();

    let uri = format!("/transaksi/{trx}/struk");
    assert_eq!(
        kirim(&app, get_dengan(&uri, &cookie2)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        kirim(&app, get_dengan(&uri, &cookie_pemilik)).await.status,
        StatusCode::OK
    );
    let tidak_ada = kirim(&app, get_dengan("/transaksi/999999/struk", &cookie_pemilik)).await;
    assert_eq!(tidak_ada.status, StatusCode::NOT_FOUND);

    // Struk transaksi batal menampilkan tanda DIBATALKAN.
    sqlx::query(
        "UPDATE transaksi SET status = 'batal', alasan_batal = 'Salah input',
             dibatalkan_oleh = kasir_id, dibatalkan_pada = now() WHERE id = $1",
    )
    .bind(trx)
    .execute(&db)
    .await
    .unwrap();
    let struk = kirim(&app, get_dengan(&uri, &cookie_pemilik)).await;
    assert!(struk.body.contains("DIBATALKAN"));
}

#[sqlx::test]
async fn pengaturan_toko_khusus_pemilik_dan_tampil_di_struk(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    assert_eq!(
        kirim(&app, get_dengan("/pengaturan", &cookie_kasir))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let body = "nama_toko=Warung+Bu+Sri&alamat=Jl.+Melati+5&telepon=0812&catatan_struk=Matur+nuwun&lebar_struk_mm=80";
    let respons = kirim(&app, post_form("/pengaturan", body, Some(&cookie_kasir))).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    let gagal = kirim(
        &app,
        post_form("/pengaturan", "nama_toko=&lebar_struk_mm=70", Some(&cookie)),
    )
    .await;
    assert_eq!(gagal.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(gagal.body.contains("Wajib diisi"));
    assert!(gagal.body.contains("Pilih 58 mm atau 80 mm"));

    let respons = kirim(&app, post_form("/pengaturan", body, Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/pengaturan?pesan=pengaturan-disimpan")
    );

    let id = buat_produk(&db, "Kopi sachet", 1_500, 10, pemilik).await;
    isi_keranjang(&db, pemilik, id, 1).await;
    let trx = transaksi::bayar(
        &db,
        pemilik,
        &bayar_tunai(2_000),
        waktu_tes(),
        chrono_tz::Asia::Jakarta,
    )
    .await
    .unwrap();
    let struk = kirim(
        &app,
        get_dengan(&format!("/transaksi/{trx}/struk"), &cookie),
    )
    .await;
    assert!(struk.body.contains("Warung Bu Sri"));
    assert!(struk.body.contains("Jl. Melati 5"));
    assert!(struk.body.contains("Matur nuwun"));
    assert!(struk.body.contains("class=\"lebar-80\""));
}

#[sqlx::test]
async fn rute_kasir_butuh_login(db: PgPool) {
    let app = app_tes(db.clone());
    for uri in ["/kasir", "/kasir/cari?q=a", "/transaksi/1/struk"] {
        let respons = kirim(&app, get(uri)).await;
        assert_eq!(respons.header("location"), Some("/login"), "{uri}");
    }
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", "", None))).await;
    assert_eq!(respons.header("hx-redirect"), Some("/login"));
}
```
<!-- /berkas -->

Tes-tes ini menguji layar kasir lewat HTTP: keranjang tetap tersimpan setelah
halaman dibuka ulang, scan barcode, pesan penolakan berstatus 200, ringkasan
total dan kembalian, pembayaran yang berpindah ke struk, struk milik kasir lain
dijawab 404, dan pengaturan toko yang tampil di struk.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Tes baru: `tests/kasir.rs` `10 passed` dan `tests/transaksi.rs` `15 passed`.
Semua tes dari tahap sebelumnya tetap lulus.

## Langkah 9 — Pemeriksaan wajib dan commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git commit -m "Tahap 5: layar kasir dan transaksi"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-5` seperti di Langkah 10 bab B1.

<!-- cocokkan: tahap-5 -->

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
