# B3 — Kategori dan produk (tag `tahap-3`)

Di tahap ini pemilik bisa mengelola katalog: kategori, produk, harga, dan stok
awal. Kita juga membuat fondasi terpenting untuk tahap berikutnya: fungsi
`ubah_stok`, satu-satunya pintu untuk mengubah stok.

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

Transaksi database, `JOIN`, dan `LIMIT`/`OFFSET` dijelaskan di
[A13 — Dasar web](A13-dasar-web.md).

## Cara 1: mencoba hasil akhirnya dari tag

```bash
git checkout tahap-3
cargo run
docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
```

- Menu **Produk** menampilkan 25 produk demo. Mengetik di kotak cari memperbarui
  tabel tanpa memuat ulang halaman.
- **Tambah produk** dengan barcode yang sudah dipakai: pesan ramah tampil di
  bawah isian barcode.
- **Ubah** produk tidak bisa mengubah stok.
- **Kelola kategori**: menghapus kategori membuat produknya "Tanpa kategori".

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B2](B02-login.md). Untuk
mulai dari bab ini saja, ikuti petunjuk "Cara 2" di [B2](B02-login.md) dengan
tag `tahap-2`.

## Langkah 1 — Migrasi tabel `kategori`, `produk`, dan `mutasi_stok`

**Buat `migrations/0003_produk_stok.sql`:**

<!-- berkas: migrations/0003_produk_stok.sql dari tahap-3 -->
```sql
-- Kategori, katalog produk, dan jejak setiap perubahan stok.
CREATE TABLE kategori (
    id   BIGSERIAL PRIMARY KEY,
    nama TEXT NOT NULL UNIQUE
);

CREATE TABLE produk (
    id              BIGSERIAL PRIMARY KEY,
    kategori_id     BIGINT REFERENCES kategori (id) ON DELETE SET NULL,
    barcode         TEXT UNIQUE,          -- NULL jika tidak ada; jangan simpan string kosong
    nama            TEXT NOT NULL,
    satuan          TEXT NOT NULL DEFAULT 'pcs',
    harga_jual      BIGINT NOT NULL CHECK (harga_jual > 0),
    harga_beli      BIGINT NOT NULL DEFAULT 0 CHECK (harga_beli >= 0),
    stok            INTEGER NOT NULL DEFAULT 0 CHECK (stok >= 0),
    stok_minimum    INTEGER NOT NULL DEFAULT 0 CHECK (stok_minimum >= 0),
    aktif           BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now(),
    diperbarui_pada TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE mutasi_stok (
    id           BIGSERIAL PRIMARY KEY,
    produk_id    BIGINT NOT NULL REFERENCES produk (id),
    jenis        TEXT NOT NULL CHECK (jenis IN ('stok_awal', 'masuk', 'penyesuaian', 'penjualan', 'pembatalan')),
    jumlah       INTEGER NOT NULL CHECK (jumlah <> 0),   -- positif bertambah, negatif berkurang
    stok_setelah INTEGER NOT NULL CHECK (stok_setelah >= 0),
    transaksi_id BIGINT,                                 -- foreign key ditambahkan di 0004
    pengguna_id  BIGINT NOT NULL REFERENCES pengguna (id),
    catatan      TEXT NOT NULL DEFAULT '',
    dibuat_pada  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_mutasi_produk ON mutasi_stok (produk_id, dibuat_pada DESC);
```
<!-- /berkas -->

Perhatikan constraint yang menjadi pengaman terakhir:

- `stok >= 0`: stok tidak pernah negatif, apa pun yang terjadi di kode.
- `harga_jual > 0` dan `harga_beli >= 0`.
- `barcode UNIQUE`: dua produk tidak boleh berbagi barcode. Produk tanpa barcode
  menyimpan `NULL`, bukan teks kosong, karena `UNIQUE` mengizinkan banyak `NULL`
  tetapi hanya satu teks kosong.
- `jumlah <> 0` di mutasi: setiap mutasi benar-benar mengubah stok.
- `kategori_id ... ON DELETE SET NULL` membuat produk otomatis "Tanpa kategori"
  saat kategorinya dihapus, tanpa kode Rust tambahan.
- Tabel `mutasi_stok` adalah buku catatan: setiap perubahan stok, dari mana pun
  asalnya, dicatat di sini bersama siapa pelakunya.

## Langkah 2 — Model produk, kategori, dan mutasi stok

**Ganti isi `src/models/mod.rs`:**

<!-- beda: src/models/mod.rs tahap-2..tahap-3 -->
```diff
@@ -2,8 +2,69 @@
 
 pub mod pengaturan;
 pub mod pengguna;
+pub mod produk;
+pub mod stok;
+
+/// Jumlah baris per halaman untuk daftar panjang.
+pub const BARIS_PER_HALAMAN: i64 = 50;
+
+/// Batas atas harga satuan (Rp1 miliar). Dengan batas jumlah item, perkalian
+/// harga × jumlah tetap jauh di bawah batas `i64`.
+pub const MAKS_HARGA: i64 = 1_000_000_000;
+
+/// Batas atas stok dan jumlah item dalam satu kali input.
+pub const MAKS_STOK: i32 = 1_000_000;
 
 /// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
 #[derive(Debug, thiserror::Error)]
 #[error("nilai tidak dikenal: {0}")]
 pub struct NilaiTidakDikenal(pub String);
+
+/// Satu halaman hasil dari daftar panjang.
+///
+/// `T` adalah parameter *generic*: struct yang sama dipakai untuk halaman
+/// produk, mutasi stok, maupun transaksi.
+#[derive(Debug, Clone)]
+pub struct Halaman<T> {
+    pub isi: Vec<T>,
+    pub hal: i64,
+    pub ada_berikutnya: bool,
+}
+
+impl<T> Halaman<T> {
+    /// Membentuk halaman dari hasil query yang mengambil satu baris lebih banyak
+    /// dari `BARIS_PER_HALAMAN`. Baris ekstra itu hanya penanda bahwa masih ada
+    /// halaman berikutnya, jadi dibuang.
+    pub fn dari_baris(mut isi: Vec<T>, hal: i64) -> Halaman<T> {
+        let batas = BARIS_PER_HALAMAN as usize;
+        let ada_berikutnya = isi.len() > batas;
+        isi.truncate(batas);
+        Halaman {
+            isi,
+            hal,
+            ada_berikutnya,
+        }
+    }
+}
+
+/// `OFFSET` SQL untuk nomor halaman tertentu (dimulai dari 1).
+pub fn offset_halaman(hal: i64) -> i64 {
+    (hal.max(1) - 1) * BARIS_PER_HALAMAN
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn halaman_membuang_baris_penanda() {
+        let isi: Vec<i64> = (0..51).collect();
+        let halaman = Halaman::dari_baris(isi, 1);
+        assert_eq!(halaman.isi.len(), 50);
+        assert!(halaman.ada_berikutnya);
+
+        let sedikit = Halaman::dari_baris(vec![1, 2, 3], 2);
+        assert!(!sedikit.ada_berikutnya);
+        assert_eq!(offset_halaman(2), 50);
+    }
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/models/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/models/mod.rs dari tahap-3 -->
```rust
//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;

/// Jumlah baris per halaman untuk daftar panjang.
pub const BARIS_PER_HALAMAN: i64 = 50;

/// Batas atas harga satuan (Rp1 miliar). Dengan batas jumlah item, perkalian
/// harga × jumlah tetap jauh di bawah batas `i64`.
pub const MAKS_HARGA: i64 = 1_000_000_000;

/// Batas atas stok dan jumlah item dalam satu kali input.
pub const MAKS_STOK: i32 = 1_000_000;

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

- Konstanta `MAKS_HARGA` dan `MAKS_STOK` membatasi input. Dengan batas ini,
  perkalian harga × jumlah di Tahap 5 tidak akan pernah mendekati batas `i64`.
- `Halaman<T>` adalah struct **generic** (bab [A8](A08-trait-dan-generic.md)):
  satu definisi dipakai untuk halaman produk, mutasi stok, dan transaksi.
- `dari_baris` menerima hasil query yang sengaja mengambil satu baris lebih
  banyak dari `BARIS_PER_HALAMAN`. Jika baris ke-51 ada, berarti ada halaman
  berikutnya. Cara ini lebih murah daripada menghitung `COUNT(*)` seluruh tabel.

**Buat `src/models/produk.rs`:**

<!-- berkas: src/models/produk.rs dari tahap-3 -->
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

    /// Nama kategori untuk ditampilkan.
    pub fn label_kategori(&self) -> &str {
        self.nama_kategori.as_deref().unwrap_or("Tanpa kategori")
    }
}
```
<!-- /berkas -->

`nama_kategori` diisi dari `JOIN` dengan tabel `kategori` dan bertipe
`Option<String>`, karena produk boleh tanpa kategori.

**Buat `src/models/stok.rs`:**

<!-- berkas: src/models/stok.rs dari tahap-3 -->
```rust
//! Jenis mutasi stok dan riwayatnya.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::NilaiTidakDikenal;

/// Penyebab perubahan stok. Disimpan sebagai `TEXT` di kolom `mutasi_stok.jenis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JenisMutasi {
    StokAwal,
    Masuk,
    Penyesuaian,
    Penjualan,
    Pembatalan,
}

impl JenisMutasi {
    /// Semua varian, untuk pilihan filter di halaman riwayat.
    pub const SEMUA: [JenisMutasi; 5] = [
        JenisMutasi::StokAwal,
        JenisMutasi::Masuk,
        JenisMutasi::Penyesuaian,
        JenisMutasi::Penjualan,
        JenisMutasi::Pembatalan,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            JenisMutasi::StokAwal => "stok_awal",
            JenisMutasi::Masuk => "masuk",
            JenisMutasi::Penyesuaian => "penyesuaian",
            JenisMutasi::Penjualan => "penjualan",
            JenisMutasi::Pembatalan => "pembatalan",
        }
    }
}

impl fmt::Display for JenisMutasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            JenisMutasi::StokAwal => "Stok awal",
            JenisMutasi::Masuk => "Barang masuk",
            JenisMutasi::Penyesuaian => "Penyesuaian",
            JenisMutasi::Penjualan => "Penjualan",
            JenisMutasi::Pembatalan => "Pembatalan",
        };
        f.write_str(label)
    }
}

impl FromStr for JenisMutasi {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        JenisMutasi::SEMUA
            .into_iter()
            .find(|jenis| jenis.as_str() == teks)
            .ok_or_else(|| NilaiTidakDikenal(teks.to_string()))
    }
}

impl TryFrom<String> for JenisMutasi {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Satu baris riwayat mutasi, lengkap dengan nama produk dan pengguna.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MutasiStok {
    pub id: i64,
    pub produk_id: i64,
    pub nama_produk: String,
    #[sqlx(try_from = "String")]
    pub jenis: JenisMutasi,
    pub jumlah: i32,
    pub stok_setelah: i32,
    pub transaksi_id: Option<i64>,
    pub nama_pengguna: String,
    pub catatan: String,
    pub dibuat_pada: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jenis_mutasi_bolak_balik_dari_teks() {
        for jenis in JenisMutasi::SEMUA {
            assert_eq!(jenis.as_str().parse::<JenisMutasi>().unwrap(), jenis);
        }
        assert!("hilang".parse::<JenisMutasi>().is_err());
    }
}
```
<!-- /berkas -->

`JenisMutasi` memakai pola yang sama dengan `Peran` di Tahap 2: enum di Rust,
teks di database, dijembatani `as_str`, `FromStr`, dan `TryFrom<String>`.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `20 passed`.

## Langkah 3 — `ubah_stok` dan service produk

**Buat `src/services/stok.rs`:**

<!-- berkas: src/services/stok.rs dari tahap-3 -->
```rust
//! Satu-satunya pintu untuk mengubah stok produk (aturan 8.1).
//!
//! Kolom `produk.stok` hanya boleh diubah lewat [`ubah_stok`]. Fungsi ini selalu
//! menulis satu baris `mutasi_stok` di transaksi database yang sama, sehingga
//! setiap perubahan stok bisa ditelusuri dan berlaku invarian:
//! `produk.stok` = jumlah seluruh `mutasi_stok.jumlah` milik produk itu.

use sqlx::{Postgres, Transaction};

use crate::error::AppError;
use crate::models::stok::JenisMutasi;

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
```
<!-- /berkas -->

Tiga hal penting di `ubah_stok`:

1. **Parameter `tx: &mut Transaction`**, bukan `&PgPool`. Fungsi ini tidak bisa
   dipanggil di luar transaksi database; compiler yang menjaganya. Jika langkah
   lain di transaksi yang sama gagal, perubahan stok dan catatan mutasinya ikut
   dibatalkan.
2. **Update bersyarat** `WHERE ... AND stok + $1 >= 0`. Pemeriksaan dan perubahan
   terjadi dalam satu perintah SQL. Jika dua kasir menjual barang terakhir pada
   detik yang sama, PostgreSQL mengunci baris itu, dan hanya satu yang berhasil.
   Pola "SELECT stok, cek di Rust, lalu UPDATE" tidak aman: keduanya bisa lolos
   pemeriksaan sebelum salah satu sempat mengubah stok.
3. **`&mut **tx`**: `tx` adalah `&mut Transaction`. Satu `*` membuka referensinya
   menjadi `Transaction`, `*` kedua memakai `Deref` untuk mendapat koneksi di
   dalamnya, lalu `&mut` meminjamnya lagi untuk sqlx. Di fungsi yang memiliki
   `tx` langsung (bukan referensi), cukup `&mut *tx`.

Jika `UPDATE` tidak mengembalikan baris, fungsi mencari nama produk untuk pesan
`Konflik("Stok <nama> tidak cukup")`, atau `TidakDitemukan` jika produknya tidak
ada.

**Buat `src/services/produk.rs`:**

<!-- berkas: src/services/produk.rs dari tahap-3 -->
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

**Membuat produk dengan stok awal.** Di fungsi `buat`, produk disimpan dengan
stok 0, lalu stok awal masuk lewat `ubah_stok` dalam transaksi yang sama. Dengan
begitu berlaku *invarian* (aturan yang selalu benar): `produk.stok` selalu sama
dengan jumlah seluruh `mutasi_stok.jumlah` produk itu. Jika fungsi kembali lebih
awal karena `?`, `tx` di-*drop* tanpa `commit()`, dan sqlx otomatis membatalkan
transaksinya (*rollback*).

**Pesan ramah untuk pelanggaran constraint.** `terjemahkan_error` mengubah error
`UNIQUE` menjadi `Konflik("Barcode sudah dipakai produk lain")` dan error foreign
key menjadi `Validasi("Kategori tidak ditemukan")`. Error lain tetap
`AppError::Database`.

**Pencarian dengan SQL statis.** sqlx 0.9 menerima teks SQL berupa
`&'static str` (bab [A10](A10-lifetime.md)), jadi SQL tidak bisa dirangkai dari
input. Filter opsional ditulis dengan pola `($1 IS NULL OR ...)`: jika parameter
kosong, kondisinya selalu benar. Lihat fungsi `cari`:

- `$1::text IS NULL OR p.nama ILIKE $1 OR p.barcode ILIKE $1`: cari di nama atau
  barcode, tanpa membedakan huruf besar dan kecil.
- `pola_ilike` mengubah kata kunci menjadi pola `%kata%`, dan meng-escape `%`,
  `_`, dan `\` agar dicari apa adanya.
- `LIMIT $5 OFFSET $6` mengambil 51 baris untuk satu halaman (lihat
  `Halaman::dari_baris`).

**Barcode kosong menjadi `None`.** `normalisasi_barcode(Option<&str>)` menerima
pinjaman teks dan mengembalikan `Option<String>` baru yang sudah dibersihkan.

Tambahkan kedua modul ke **`src/services/mod.rs`** (ganti isinya):

<!-- beda: src/services/mod.rs tahap-2..tahap-3 -->
```diff
@@ -8,6 +8,8 @@ use sqlx::PgPool;
 pub mod auth;
 pub mod pengaturan;
 pub mod pengguna;
+pub mod produk;
+pub mod stok;
 
 /// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
 pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
@@ -25,3 +27,11 @@ pub fn adalah_pelanggaran_unik(error: &sqlx::Error) -> bool {
         .as_database_error()
         .is_some_and(|e| e.is_unique_violation())
 }
+
+/// `true` jika error berasal dari pelanggaran foreign key, misalnya kategori
+/// yang dipilih ternyata sudah dihapus.
+pub fn adalah_pelanggaran_fk(error: &sqlx::Error) -> bool {
+    error
+        .as_database_error()
+        .is_some_and(|e| e.is_foreign_key_violation())
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/services/mod.rs dari tahap-3 -->
```rust
//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod auth;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;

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

Hasilnya `22 passed`.

## Langkah 4 — Paginasi dan balasan setelah aksi

**Ganti isi `src/views.rs`:**

<!-- beda: src/views.rs tahap-2..tahap-3 -->
```diff
@@ -1,8 +1,8 @@
 //! Bantuan merender template Askama, data layout bersama, dan filter kustom.
 
 use askama::Template;
-use axum::http::HeaderMap;
-use axum::response::Html;
+use axum::http::{HeaderMap, HeaderValue, StatusCode};
+use axum::response::{Html, IntoResponse, Redirect, Response};
 
 use crate::error::AppError;
 use crate::models::pengguna::PenggunaLogin;
@@ -25,12 +25,78 @@ pub fn adalah_htmx(headers: &HeaderMap) -> bool {
     headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request")
 }
 
+/// Balasan setelah aksi berhasil yang berpindah halaman.
+///
+/// Request htmx dibalas header `HX-Redirect` (htmx yang memindahkan halaman),
+/// sedangkan form biasa dibalas redirect `303 See Other`.
+pub fn arahkan(headers: &HeaderMap, url: &str) -> Response {
+    if adalah_htmx(headers) {
+        let mut respons = StatusCode::OK.into_response();
+        if let Ok(nilai) = HeaderValue::from_str(url) {
+            respons.headers_mut().insert("HX-Redirect", nilai);
+        }
+        respons
+    } else {
+        Redirect::to(url).into_response()
+    }
+}
+
+/// Tautan ke halaman sebelumnya dan berikutnya untuk daftar panjang.
+pub struct Paginasi {
+    pub hal: i64,
+    pub url_sebelumnya: Option<String>,
+    pub url_berikutnya: Option<String>,
+}
+
+impl Paginasi {
+    /// Membuat tautan paginasi yang tetap membawa filter yang sedang dipakai.
+    ///
+    /// `param` berisi pasangan nama dan nilai filter; nilai kosong dilewati.
+    pub fn baru(path: &str, param: &[(&str, &str)], hal: i64, ada_berikutnya: bool) -> Paginasi {
+        let url_untuk = |nomor: i64| {
+            let mut query: Vec<String> = param
+                .iter()
+                .filter(|(_, nilai)| !nilai.is_empty())
+                .map(|(nama, nilai)| format!("{nama}={}", encode_url(nilai)))
+                .collect();
+            query.push(format!("hal={nomor}"));
+            format!("{path}?{}", query.join("&"))
+        };
+        Paginasi {
+            hal,
+            url_sebelumnya: (hal > 1).then(|| url_untuk(hal - 1)),
+            url_berikutnya: ada_berikutnya.then(|| url_untuk(hal + 1)),
+        }
+    }
+}
+
+/// Mengubah teks menjadi aman untuk query string URL (percent-encoding).
+fn encode_url(teks: &str) -> String {
+    let mut hasil = String::new();
+    for byte in teks.bytes() {
+        match byte {
+            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
+                hasil.push(char::from(byte))
+            }
+            _ => hasil.push_str(&format!("%{byte:02X}")),
+        }
+    }
+    hasil
+}
+
+/// Membaca nomor halaman dari query string; nilai tidak sah menjadi 1.
+pub fn nomor_halaman(teks: Option<&str>) -> i64 {
+    teks.and_then(|t| t.trim().parse::<i64>().ok())
+        .filter(|&n| n >= 1)
+        .unwrap_or(1)
+}
+
 /// Pesan singkat yang tampil di atas halaman.
 #[derive(Debug, Clone)]
 pub struct Pesan {
     /// `sukses` atau `gagal`, dipakai sebagai nama kelas CSS.
     pub jenis: &'static str,
-    pub teks: &'static str,
+    pub teks: String,
 }
 
 /// Memetakan kode `?pesan=<kode>` ke teks tetap.
@@ -38,10 +104,10 @@ pub struct Pesan {
 /// Teks tidak pernah diambil langsung dari URL, supaya orang lain tidak bisa
 /// membuat tautan yang menampilkan pesan palsu di aplikasi kita.
 pub fn pesan_dari_kode(kode: &str) -> Option<Pesan> {
-    let sukses = |teks| {
+    let sukses = |teks: &str| {
         Some(Pesan {
             jenis: "sukses",
-            teks,
+            teks: teks.to_string(),
         })
     };
     match kode {
@@ -102,11 +168,11 @@ impl Layout {
         self
     }
 
-    /// Menambahkan pesan gagal dengan teks tetap.
-    pub fn dengan_pesan_gagal(mut self, teks: &'static str) -> Layout {
+    /// Menambahkan pesan gagal, misalnya hasil validasi yang ditolak.
+    pub fn dengan_pesan_gagal(mut self, teks: impl Into<String>) -> Layout {
         self.pesan = Some(Pesan {
             jenis: "gagal",
-            teks,
+            teks: teks.into(),
         });
         self
     }
@@ -150,3 +216,39 @@ pub mod filters {
         Ok(format_tanggal(nilai.borrow()))
     }
 }
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn paginasi_membawa_filter_dan_melewati_nilai_kosong() {
+        let p = Paginasi::baru("/produk", &[("q", "mi goreng"), ("kategori", "")], 2, true);
+        assert_eq!(
+            p.url_sebelumnya.as_deref(),
+            Some("/produk?q=mi%20goreng&hal=1")
+        );
+        assert_eq!(
+            p.url_berikutnya.as_deref(),
+            Some("/produk?q=mi%20goreng&hal=3")
+        );
+
+        let awal = Paginasi::baru("/produk", &[], 1, false);
+        assert!(awal.url_sebelumnya.is_none());
+        assert!(awal.url_berikutnya.is_none());
+    }
+
+    #[test]
+    fn nomor_halaman_tidak_sah_menjadi_satu() {
+        assert_eq!(nomor_halaman(None), 1);
+        assert_eq!(nomor_halaman(Some("3")), 3);
+        assert_eq!(nomor_halaman(Some("0")), 1);
+        assert_eq!(nomor_halaman(Some("abc")), 1);
+    }
+
+    #[test]
+    fn kode_pesan_tidak_dikenal_diabaikan() {
+        assert!(pesan_dari_kode("produk-dibuat").is_some());
+        assert!(pesan_dari_kode("<script>").is_none());
+    }
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/views.rs</code> setelah diubah</summary>

<!-- berkas: src/views.rs dari tahap-3 -->
```rust
//! Bantuan merender template Askama, data layout bersama, dan filter kustom.

use askama::Template;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;

/// Merender template menjadi HTML yang siap dikirim axum.
///
/// `impl Template` berarti "tipe apa pun yang mengimplementasikan trait
/// `Template`". Setiap struct halaman punya tipe berbeda, dan satu fungsi ini
/// bisa merender semuanya.
pub fn render(template: &impl Template) -> Result<Html<String>, AppError> {
    Ok(Html(template.render()?))
}

/// `true` jika request dikirim oleh htmx (punya header `HX-Request`).
///
/// Saat pengguna menekan tombol Back dan halaman tidak ada di cache, htmx
/// meminta halaman penuh dengan header `HX-History-Restore-Request`.
/// Request seperti itu harus dijawab dengan halaman penuh, bukan partial.
pub fn adalah_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request")
}

/// Balasan setelah aksi berhasil yang berpindah halaman.
///
/// Request htmx dibalas header `HX-Redirect` (htmx yang memindahkan halaman),
/// sedangkan form biasa dibalas redirect `303 See Other`.
pub fn arahkan(headers: &HeaderMap, url: &str) -> Response {
    if adalah_htmx(headers) {
        let mut respons = StatusCode::OK.into_response();
        if let Ok(nilai) = HeaderValue::from_str(url) {
            respons.headers_mut().insert("HX-Redirect", nilai);
        }
        respons
    } else {
        Redirect::to(url).into_response()
    }
}

/// Tautan ke halaman sebelumnya dan berikutnya untuk daftar panjang.
pub struct Paginasi {
    pub hal: i64,
    pub url_sebelumnya: Option<String>,
    pub url_berikutnya: Option<String>,
}

impl Paginasi {
    /// Membuat tautan paginasi yang tetap membawa filter yang sedang dipakai.
    ///
    /// `param` berisi pasangan nama dan nilai filter; nilai kosong dilewati.
    pub fn baru(path: &str, param: &[(&str, &str)], hal: i64, ada_berikutnya: bool) -> Paginasi {
        let url_untuk = |nomor: i64| {
            let mut query: Vec<String> = param
                .iter()
                .filter(|(_, nilai)| !nilai.is_empty())
                .map(|(nama, nilai)| format!("{nama}={}", encode_url(nilai)))
                .collect();
            query.push(format!("hal={nomor}"));
            format!("{path}?{}", query.join("&"))
        };
        Paginasi {
            hal,
            url_sebelumnya: (hal > 1).then(|| url_untuk(hal - 1)),
            url_berikutnya: ada_berikutnya.then(|| url_untuk(hal + 1)),
        }
    }
}

/// Mengubah teks menjadi aman untuk query string URL (percent-encoding).
fn encode_url(teks: &str) -> String {
    let mut hasil = String::new();
    for byte in teks.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                hasil.push(char::from(byte))
            }
            _ => hasil.push_str(&format!("%{byte:02X}")),
        }
    }
    hasil
}

/// Membaca nomor halaman dari query string; nilai tidak sah menjadi 1.
pub fn nomor_halaman(teks: Option<&str>) -> i64 {
    teks.and_then(|t| t.trim().parse::<i64>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(1)
}

/// Pesan singkat yang tampil di atas halaman.
#[derive(Debug, Clone)]
pub struct Pesan {
    /// `sukses` atau `gagal`, dipakai sebagai nama kelas CSS.
    pub jenis: &'static str,
    pub teks: String,
}

/// Memetakan kode `?pesan=<kode>` ke teks tetap.
///
/// Teks tidak pernah diambil langsung dari URL, supaya orang lain tidak bisa
/// membuat tautan yang menampilkan pesan palsu di aplikasi kita.
pub fn pesan_dari_kode(kode: &str) -> Option<Pesan> {
    let sukses = |teks: &str| {
        Some(Pesan {
            jenis: "sukses",
            teks: teks.to_string(),
        })
    };
    match kode {
        "keluar" => sukses("Anda sudah keluar."),
        "password-diganti" => sukses("Password berhasil diganti."),
        "pengguna-dibuat" => sukses("Akun berhasil dibuat."),
        "status-pengguna" => sukses("Status akun berhasil diperbarui."),
        "password-direset" => sukses("Password akun berhasil diatur ulang."),
        "produk-dibuat" => sukses("Produk berhasil ditambahkan."),
        "produk-diubah" => sukses("Produk berhasil diperbarui."),
        "status-produk" => sukses("Status produk berhasil diperbarui."),
        "kategori-dibuat" => sukses("Kategori berhasil ditambahkan."),
        "kategori-diubah" => sukses("Nama kategori berhasil diganti."),
        "kategori-dihapus" => sukses("Kategori dihapus. Produknya kini tanpa kategori."),
        "stok-masuk" => sukses("Barang masuk berhasil dicatat."),
        "stok-disesuaikan" => sukses("Stok berhasil disesuaikan."),
        "stok-sama" => sukses("Stok fisik sama dengan stok sistem; tidak ada perubahan."),
        "pengaturan-disimpan" => sukses("Pengaturan toko berhasil disimpan."),
        "transaksi-dibatalkan" => sukses("Transaksi berhasil dibatalkan dan stok dikembalikan."),
        _ => None,
    }
}

/// Data yang dibutuhkan `base.html` dan `nav.html` di setiap halaman.
pub struct Layout {
    pub judul: String,
    /// Pengguna yang sedang login; `None` di halaman login dan halaman error.
    pub pengguna: Option<PenggunaLogin>,
    /// Nama menu yang sedang aktif, misalnya `produk`, untuk menandai navigasi.
    pub menu: &'static str,
    pub pesan: Option<Pesan>,
}

impl Layout {
    /// Layout untuk halaman milik pengguna yang sudah login.
    pub fn baru(judul: impl Into<String>, menu: &'static str, pengguna: &PenggunaLogin) -> Layout {
        Layout {
            judul: judul.into(),
            pengguna: Some(pengguna.clone()),
            menu,
            pesan: None,
        }
    }

    /// Layout tanpa pengguna, misalnya untuk halaman login dan halaman error.
    pub fn tamu(judul: impl Into<String>) -> Layout {
        Layout {
            judul: judul.into(),
            pengguna: None,
            menu: "",
            pesan: None,
        }
    }

    /// Menambahkan pesan dari kode `?pesan=`, jika kodenya dikenal.
    pub fn dengan_pesan(mut self, kode: Option<&str>) -> Layout {
        self.pesan = kode.and_then(pesan_dari_kode);
        self
    }

    /// Menambahkan pesan gagal, misalnya hasil validasi yang ditolak.
    pub fn dengan_pesan_gagal(mut self, teks: impl Into<String>) -> Layout {
        self.pesan = Some(Pesan {
            jenis: "gagal",
            teks: teks.into(),
        });
        self
    }
}

/// Parameter `?pesan=<kode>` yang dibaca halaman setelah redirect.
#[derive(Debug, Default, serde::Deserialize)]
pub struct ParamPesan {
    pub pesan: Option<String>,
}

/// Filter kustom Askama.
///
/// Askama mencari filter kustom di modul bernama `filters` yang terlihat dari
/// tempat struct template didefinisikan. Karena itu setiap file `routes/*.rs`
/// yang templatenya memakai filter menulis `use crate::views::filters;`.
pub mod filters {
    use std::borrow::Borrow;

    use chrono::DateTime;
    use chrono_tz::Tz;

    use crate::util::rupiah::format_rupiah;
    use crate::util::waktu::format_tanggal;

    /// `{{ harga|rupiah }}` menampilkan `12500` sebagai `Rp12.500`.
    ///
    /// `Borrow<i64>` membuat filter ini menerima `i64` maupun `&i64`,
    /// karena Askama kadang meneruskan nilai dan kadang referensinya.
    #[askama::filter_fn]
    pub fn rupiah<T: Borrow<i64>>(nilai: T, _: &dyn askama::Values) -> askama::Result<String> {
        Ok(format_rupiah(*nilai.borrow()))
    }

    /// `{{ waktu|tanggal }}` menampilkan waktu sebagai `04/12/2026 08:37`.
    #[askama::filter_fn]
    pub fn tanggal<T: Borrow<DateTime<Tz>>>(
        nilai: T,
        _: &dyn askama::Values,
    ) -> askama::Result<String> {
        Ok(format_tanggal(nilai.borrow()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paginasi_membawa_filter_dan_melewati_nilai_kosong() {
        let p = Paginasi::baru("/produk", &[("q", "mi goreng"), ("kategori", "")], 2, true);
        assert_eq!(
            p.url_sebelumnya.as_deref(),
            Some("/produk?q=mi%20goreng&hal=1")
        );
        assert_eq!(
            p.url_berikutnya.as_deref(),
            Some("/produk?q=mi%20goreng&hal=3")
        );

        let awal = Paginasi::baru("/produk", &[], 1, false);
        assert!(awal.url_sebelumnya.is_none());
        assert!(awal.url_berikutnya.is_none());
    }

    #[test]
    fn nomor_halaman_tidak_sah_menjadi_satu() {
        assert_eq!(nomor_halaman(None), 1);
        assert_eq!(nomor_halaman(Some("3")), 3);
        assert_eq!(nomor_halaman(Some("0")), 1);
        assert_eq!(nomor_halaman(Some("abc")), 1);
    }

    #[test]
    fn kode_pesan_tidak_dikenal_diabaikan() {
        assert!(pesan_dari_kode("produk-dibuat").is_some());
        assert!(pesan_dari_kode("<script>").is_none());
    }
}
```
<!-- /berkas -->

</details>

- `arahkan(headers, url)`: setelah aksi berhasil, request htmx dibalas header
  `HX-Redirect`, sedangkan form biasa dibalas redirect 303.
- `Paginasi::baru` membuat tautan "Sebelumnya" dan "Berikutnya" yang tetap
  membawa filter yang sedang dipakai. Closure `url_untuk` memakai rangkaian
  iterator `filter` → `map` → `collect` (bab [A7](A07-koleksi-dan-iterator.md)).
- `nomor_halaman` mengubah `?hal=` menjadi angka; nilai yang tidak sah menjadi 1.
- `dengan_pesan_gagal` kini menerima `impl Into<String>`, sehingga bisa diberi
  teks tetap maupun `String` hasil `format!`.

**Buat `templates/komponen/paginasi.html`:**

<!-- berkas: templates/komponen/paginasi.html dari tahap-3 -->
```html
{% if paginasi.url_sebelumnya.is_some() || paginasi.url_berikutnya.is_some() %}
<nav class="paginasi" aria-label="Halaman">
  <ul>
    <li>{% if let Some(url) = paginasi.url_sebelumnya %}<a href="{{ url }}">&larr; Sebelumnya</a>{% endif %}</li>
  </ul>
  <ul>
    <li>Halaman {{ paginasi.hal }}</li>
  </ul>
  <ul>
    <li>{% if let Some(url) = paginasi.url_berikutnya %}<a href="{{ url }}">Berikutnya &rarr;</a>{% endif %}</li>
  </ul>
</nav>
{% endif %}
```
<!-- /berkas -->

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `25 passed`: tiga tes baru di `views.rs`.

## Langkah 5 — Kelola kategori

Seperti di B2, rute baru baru dikompilasi setelah didaftarkan di
`src/routes/mod.rs` pada Langkah 7.

**Buat `templates/kategori/daftar.html`:**

<!-- berkas: templates/kategori/daftar.html dari tahap-3 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<hgroup>
  <h1>Kategori</h1>
  <p><a href="/produk">&larr; Kembali ke produk</a></p>
</hgroup>
<form method="post" action="/kategori" class="form-sempit">
  {% call m::field("Nama kategori baru", "nama", nama_baru, error.untuk("nama")) %}{% endcall %}
  <button type="submit">Tambah kategori</button>
</form>
{% if kategori.is_empty() %}
<p>Belum ada kategori.</p>
{% else %}
<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr><th>Nama</th><th class="angka">Jumlah produk</th><th>Aksi</th></tr>
  </thead>
  <tbody>
    {% for k in kategori %}
    <tr>
      <td>
        <form method="post" action="/kategori/{{ k.id }}">
          <fieldset role="group">
            <input type="text" name="nama" value="{{ k.nama }}" aria-label="Nama kategori {{ k.nama }}" required maxlength="50">
            <button type="submit" class="outline">Ganti nama</button>
          </fieldset>
        </form>
      </td>
      <td class="angka">{{ k.jumlah_produk }}</td>
      <td>
        <form method="post" action="/kategori/{{ k.id }}/hapus"
              hx-post="/kategori/{{ k.id }}/hapus"
              hx-confirm="Hapus kategori {{ k.nama }}? {{ k.jumlah_produk }} produk akan menjadi tanpa kategori.">
          <button type="submit" class="secondary outline">Hapus</button>
        </form>
      </td>
    </tr>
    {% endfor %}
  </tbody>
</table>
</div>
{% endif %}
{% endblock %}
```
<!-- /berkas -->

**Buat `src/routes/kategori.rs`:**

<!-- berkas: src/routes/kategori.rs dari tahap-3 -->
```rust
//! Kelola kategori produk (khusus pemilik).

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::Kategori;
use crate::services;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, arahkan, render};

#[derive(Template)]
#[template(path = "kategori/daftar.html")]
struct HalamanKategori {
    layout: Layout,
    kategori: Vec<Kategori>,
    nama_baru: String,
    error: ErrorForm,
}

async fn halaman(
    state: &AppState,
    pemilik: &PenggunaLogin,
    pesan: Option<&str>,
) -> Result<HalamanKategori, AppError> {
    Ok(HalamanKategori {
        layout: Layout::baru("Kategori", "produk", pemilik).dengan_pesan(pesan),
        kategori: services::produk::daftar_kategori(&state.db).await?,
        nama_baru: String::new(),
        error: ErrorForm::default(),
    })
}

/// `GET /kategori`
pub async fn daftar(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    render(&halaman(&state, &pemilik, param.pesan.as_deref()).await?)
}

#[derive(Deserialize)]
pub struct KategoriForm {
    nama: String,
}

/// `POST /kategori`: tambah kategori.
pub async fn buat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<KategoriForm>,
) -> Result<Response, AppError> {
    let pesan_error = match validasi::teks_wajib(&form.nama, 50) {
        Ok(nama) => match services::produk::buat_kategori(&state.db, &nama).await {
            Ok(_) => return Ok(Redirect::to("/kategori?pesan=kategori-dibuat").into_response()),
            Err(AppError::Konflik(pesan)) => pesan,
            Err(e) => return Err(e),
        },
        Err(pesan) => pesan,
    };

    let mut halaman = halaman(&state, &pemilik, None).await?;
    halaman.nama_baru = form.nama;
    halaman.error = ErrorForm(vec![ErrorField::baru("nama", pesan_error)]);
    Ok((StatusCode::UNPROCESSABLE_ENTITY, render(&halaman)?).into_response())
}

/// `POST /kategori/{id}`: ganti nama kategori.
pub async fn ganti_nama(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    Form(form): Form<KategoriForm>,
) -> Result<Response, AppError> {
    let pesan_error = match validasi::teks_wajib(&form.nama, 50) {
        Ok(nama) => match services::produk::ganti_nama_kategori(&state.db, id, &nama).await {
            Ok(()) => return Ok(Redirect::to("/kategori?pesan=kategori-diubah").into_response()),
            Err(AppError::Konflik(pesan)) => pesan,
            Err(e) => return Err(e),
        },
        Err(pesan) => pesan,
    };

    let mut halaman = halaman(&state, &pemilik, None).await?;
    halaman.layout = halaman
        .layout
        .dengan_pesan_gagal(format!("Nama kategori belum diganti: {pesan_error}"));
    Ok((StatusCode::UNPROCESSABLE_ENTITY, render(&halaman)?).into_response())
}

/// `POST /kategori/{id}/hapus`: produk di dalamnya menjadi tanpa kategori.
pub async fn hapus(
    State(state): State<AppState>,
    Pemilik(_pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    services::produk::hapus_kategori(&state.db, id).await?;
    Ok(arahkan(&headers, "/kategori?pesan=kategori-dihapus"))
}
```
<!-- /berkas -->

Halaman kategori sederhana: satu form untuk menambah, dan setiap baris punya form
ganti nama dan tombol hapus. Kesalahan (misalnya nama kategori sudah ada)
dirender ulang di halaman yang sama dengan pesan gagal.

## Langkah 6 — Daftar, pencarian, dan form produk

**Buat empat template produk.** `_baris.html` adalah satu baris tabel,
`_tabel.html` adalah tabel lengkap (dipakai juga sebagai jawaban htmx),
`daftar.html` adalah halaman penuh, dan `form.html` dipakai untuk tambah maupun
ubah.

<!-- berkas: templates/produk/_baris.html dari tahap-3 -->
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

<!-- berkas: templates/produk/_tabel.html dari tahap-3 -->
```html
{% if produk.is_empty() %}
<p>Tidak ada produk yang cocok.</p>
{% else %}
<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr>
      <th>Nama</th>
      <th>Kategori</th>
      <th class="angka">Harga jual</th>
      {% if boleh_kelola %}<th class="angka">Harga beli</th>{% endif %}
      <th class="angka">Stok</th>
      <th>Status</th>
      {% if boleh_kelola %}<th>Aksi</th>{% endif %}
    </tr>
  </thead>
  <tbody>
    {% for p in produk %}
    {% include "produk/_baris.html" %}
    {% endfor %}
  </tbody>
</table>
</div>
{% endif %}
{% include "komponen/paginasi.html" %}
```
<!-- /berkas -->

<!-- berkas: templates/produk/daftar.html dari tahap-3 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Produk</h1>
  <p>Katalog barang yang dijual di toko.</p>
</hgroup>
{% if boleh_kelola %}
<div class="aksi-baris">
  <a href="/produk/baru" role="button">Tambah produk</a>
  <a href="/kategori" role="button" class="secondary outline">Kelola kategori</a>
</div>
{% endif %}
<form method="get" action="/produk" class="filter" role="search">
  <div>
    <label for="q">Cari</label>
    {#- Mengetik memperbarui tabel langsung tanpa memuat ulang halaman. #}
    <input type="search" id="q" name="q" value="{{ filter.q }}" placeholder="Nama atau barcode"
           hx-get="/produk" hx-trigger="input changed delay:300ms, search"
           hx-target="#tabel-produk" hx-swap="innerHTML" hx-push-url="true"
           hx-include="closest form" hx-indicator="#muat-produk">
  </div>
  <div>
    <label for="kategori">Kategori</label>
    <select id="kategori" name="kategori">
      <option value="">Semua kategori</option>
      <option value="tanpa" {% if filter.kategori == "tanpa" %}selected{% endif %}>Tanpa kategori</option>
      {% for k in kategori %}
      <option value="{{ k.id }}" {% if filter.kategori == k.id.to_string() %}selected{% endif %}>{{ k.nama }}</option>
      {% endfor %}
    </select>
  </div>
  <div>
    <label for="status">Status</label>
    <select id="status" name="status">
      <option value="aktif" {% if filter.status == "aktif" %}selected{% endif %}>Aktif</option>
      <option value="nonaktif" {% if filter.status == "nonaktif" %}selected{% endif %}>Nonaktif</option>
      <option value="semua" {% if filter.status == "semua" %}selected{% endif %}>Semua</option>
    </select>
  </div>
  <div>
    <button type="submit" class="secondary">Terapkan</button>
  </div>
</form>
<p id="muat-produk" class="htmx-indicator"><span aria-busy="true">Mencari…</span></p>
<div id="tabel-produk">
  {% include "produk/_tabel.html" %}
</div>
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: templates/produk/form.html dari tahap-3 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<h1>{{ layout.judul }}</h1>
<form method="post" action="{{ aksi }}" class="form-sedang">
  {% call m::field("Nama produk", "nama", form.nama, error.untuk("nama")) %}{% endcall %}
  {% call m::field("Barcode (opsional)", "barcode", form.barcode, error.untuk("barcode")) %}{% endcall %}

  <label for="kategori_id">Kategori</label>
  {% if let Some(pesan) = error.untuk("kategori_id") %}
  <select id="kategori_id" name="kategori_id" aria-invalid="true" aria-describedby="kategori_id-error">
  {% else %}
  <select id="kategori_id" name="kategori_id">
  {% endif %}
    <option value="">Tanpa kategori</option>
    {% for k in kategori %}
    <option value="{{ k.id }}" {% if form.kategori_id == k.id.to_string() %}selected{% endif %}>{{ k.nama }}</option>
    {% endfor %}
  </select>
  {% if let Some(pesan) = error.untuk("kategori_id") %}<small class="error-field" id="kategori_id-error">{{ pesan }}</small>{% endif %}

  {% call m::field("Satuan (misalnya pcs, bungkus, kg)", "satuan", form.satuan, error.untuk("satuan")) %}{% endcall %}
  <div class="grid">
    <div>{% call m::field("Harga jual (Rp)", "harga_jual", form.harga_jual, error.untuk("harga_jual")) %}{% endcall %}</div>
    <div>{% call m::field("Harga beli / modal (Rp)", "harga_beli", form.harga_beli, error.untuk("harga_beli")) %}{% endcall %}</div>
  </div>
  <div class="grid">
    {% if baru %}
    <div>{% call m::field("Stok awal", "stok_awal", form.stok_awal, error.untuk("stok_awal")) %}{% endcall %}</div>
    {% endif %}
    <div>{% call m::field("Stok minimum", "stok_minimum", form.stok_minimum, error.untuk("stok_minimum")) %}{% endcall %}</div>
  </div>
  {% if let Some(stok) = stok_sekarang %}
  <p><small>Stok saat ini: <strong>{{ stok }}</strong>. Stok tidak bisa diubah di sini; gunakan menu barang masuk atau stok opname.</small></p>
  {% endif %}
  <div class="grid">
    <a href="/produk" role="button" class="secondary outline">Batal</a>
    <button type="submit">Simpan</button>
  </div>
</form>
{% endblock %}
```
<!-- /berkas -->

Kotak cari di `daftar.html` memperbarui tabel sambil mengetik:

- `hx-get="/produk"` mengirim request GET ke path yang sama dengan halaman.
- `hx-trigger="input changed delay:300ms, search"` menunggu 300 ms setelah
  ketikan terakhir, supaya tidak mengirim request di setiap huruf.
- `hx-target="#tabel-produk"` dan `hx-swap="innerHTML"` mengganti isi tabel saja.
- `hx-push-url="true"` memperbarui URL di browser, jadi hasil pencarian bisa
  di-bookmark dan tombol Back tetap bekerja.
- `hx-include="closest form"` ikut mengirim filter kategori dan status.

Form produk dipakai untuk tambah dan ubah. `{% if baru %}` menampilkan isian
stok awal hanya di form tambah, sedangkan `{% if let Some(stok) = stok_sekarang %}`
menampilkan stok saat ini di form ubah. Stok produk yang sudah ada hanya bisa
berubah lewat halaman stok di Tahap 4.

**Buat `src/routes/produk.rs`:**

<!-- berkas: src/routes/produk.rs dari tahap-3 -->
```rust
//! Daftar, pencarian, tambah, dan ubah produk.
//!
//! Semua pengguna bisa melihat daftar produk; hanya pemilik yang bisa mengubahnya.

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::{Kategori, Produk};
use crate::models::{MAKS_HARGA, MAKS_STOK};
use crate::routes::AktifForm;
use crate::services;
use crate::services::produk::{DataProduk, FilterKategori, FilterProduk, FilterStatus};
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, Paginasi, adalah_htmx, filters, nomor_halaman, render};

/// Parameter query string `GET /produk`.
#[derive(Debug, Default, Deserialize)]
pub struct ParamProduk {
    q: Option<String>,
    kategori: Option<String>,
    status: Option<String>,
    hal: Option<String>,
    pesan: Option<String>,
}

/// Isian filter apa adanya, untuk diisikan kembali ke form filter.
pub struct IsianFilter {
    q: String,
    kategori: String,
    status: String,
}

/// Mengubah parameter URL menjadi filter. Nilai yang tidak dikenal diabaikan
/// (memakai bawaan), karena URL bisa diketik bebas oleh siapa saja.
fn baca_filter(param: &ParamProduk) -> (FilterProduk, IsianFilter) {
    let q = param.q.clone().unwrap_or_default();
    let kategori_teks = param.kategori.clone().unwrap_or_default();
    let kategori = match kategori_teks.as_str() {
        "" => FilterKategori::Semua,
        "tanpa" => FilterKategori::TanpaKategori,
        teks => teks
            .parse::<i64>()
            .map(FilterKategori::Id)
            .unwrap_or(FilterKategori::Semua),
    };
    let (status, status_teks) = match param.status.as_deref() {
        Some("nonaktif") => (FilterStatus::Nonaktif, "nonaktif"),
        Some("semua") => (FilterStatus::Semua, "semua"),
        _ => (FilterStatus::Aktif, "aktif"),
    };
    (
        FilterProduk {
            kata: q.clone(),
            kategori,
            status,
        },
        IsianFilter {
            q,
            kategori: kategori_teks,
            status: status_teks.to_string(),
        },
    )
}

#[derive(Template)]
#[template(path = "produk/daftar.html")]
struct HalamanDaftarProduk {
    layout: Layout,
    filter: IsianFilter,
    kategori: Vec<Kategori>,
    produk: Vec<Produk>,
    paginasi: Paginasi,
    boleh_kelola: bool,
}

/// Partial tabel produk untuk pencarian langsung (htmx).
#[derive(Template)]
#[template(path = "produk/_tabel.html")]
struct TabelProduk {
    produk: Vec<Produk>,
    paginasi: Paginasi,
    boleh_kelola: bool,
}

/// Partial satu baris produk untuk aksi aktif/nonaktif (htmx).
#[derive(Template)]
#[template(path = "produk/_baris.html")]
struct BarisProduk {
    p: Produk,
    boleh_kelola: bool,
}

/// `GET /produk?q=&kategori=&status=&hal=`
pub async fn daftar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    headers: HeaderMap,
    Query(param): Query<ParamProduk>,
) -> Result<Response, AppError> {
    let (filter, isian) = baca_filter(&param);
    let hal = nomor_halaman(param.hal.as_deref());
    let hasil = services::produk::cari(&state.db, &filter, hal).await?;
    let paginasi = Paginasi::baru(
        "/produk",
        &[
            ("q", &isian.q),
            ("kategori", &isian.kategori),
            ("status", &isian.status),
        ],
        hasil.hal,
        hasil.ada_berikutnya,
    );
    let boleh_kelola = pengguna.adalah_pemilik();

    let mut respons = if adalah_htmx(&headers) {
        render(&TabelProduk {
            produk: hasil.isi,
            paginasi,
            boleh_kelola,
        })?
        .into_response()
    } else {
        render(&HalamanDaftarProduk {
            layout: Layout::baru("Produk", "produk", &pengguna)
                .dengan_pesan(param.pesan.as_deref()),
            filter: isian,
            kategori: services::produk::daftar_kategori(&state.db).await?,
            produk: hasil.isi,
            paginasi,
            boleh_kelola,
        })?
        .into_response()
    };
    // URL yang sama menghasilkan isi berbeda menurut header HX-Request.
    // `Vary` memberi tahu browser agar tidak tertukar saat memakai cache.
    respons
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("HX-Request"));
    Ok(respons)
}

/// Isian form produk apa adanya dari browser.
///
/// `#[serde(default)]` membuat field yang tidak dikirim menjadi string kosong,
/// misalnya `stok_awal` yang tidak ada di form ubah.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProdukForm {
    nama: String,
    barcode: String,
    kategori_id: String,
    satuan: String,
    harga_jual: String,
    harga_beli: String,
    stok_awal: String,
    stok_minimum: String,
}

impl ProdukForm {
    fn dari_produk(p: &Produk) -> ProdukForm {
        ProdukForm {
            nama: p.nama.clone(),
            barcode: p.barcode.clone().unwrap_or_default(),
            kategori_id: p.kategori_id.map(|id| id.to_string()).unwrap_or_default(),
            satuan: p.satuan.clone(),
            harga_jual: p.harga_jual.to_string(),
            harga_beli: p.harga_beli.to_string(),
            stok_awal: String::new(),
            stok_minimum: p.stok_minimum.to_string(),
        }
    }

    /// Memeriksa isian. Hasilnya data produk dan stok awal (0 jika kosong).
    fn validasi(&self) -> Result<(DataProduk, i32), Vec<ErrorField>> {
        let mut error = Vec::new();

        let nama = validasi::teks_wajib(&self.nama, 200)
            .map_err(|p| error.push(ErrorField::baru("nama", p)))
            .ok();
        let barcode = validasi::teks_opsional(&self.barcode, 64)
            .map_err(|p| error.push(ErrorField::baru("barcode", p)))
            .ok();
        let kategori_id = match self.kategori_id.trim() {
            "" => Some(None),
            teks => teks
                .parse::<i64>()
                .map(Some)
                .map_err(|_| error.push(ErrorField::baru("kategori_id", "Kategori tidak valid")))
                .ok(),
        };
        let satuan = validasi::teks_wajib(&self.satuan, 20)
            .map_err(|p| error.push(ErrorField::baru("satuan", p)))
            .ok();
        let harga_jual = validasi::uang(&self.harga_jual, MAKS_HARGA)
            .and_then(|h| {
                if h > 0 {
                    Ok(h)
                } else {
                    Err("Harga jual harus lebih dari 0".to_string())
                }
            })
            .map_err(|p| error.push(ErrorField::baru("harga_jual", p)))
            .ok();
        let harga_beli = if self.harga_beli.trim().is_empty() {
            Some(0)
        } else {
            validasi::uang(&self.harga_beli, MAKS_HARGA)
                .map_err(|p| error.push(ErrorField::baru("harga_beli", p)))
                .ok()
        };
        let stok_awal = bilangan_opsional(&self.stok_awal)
            .map_err(|p| error.push(ErrorField::baru("stok_awal", p)))
            .ok();
        let stok_minimum = bilangan_opsional(&self.stok_minimum)
            .map_err(|p| error.push(ErrorField::baru("stok_minimum", p)))
            .ok();

        match (
            nama,
            barcode,
            kategori_id,
            satuan,
            harga_jual,
            harga_beli,
            stok_awal,
            stok_minimum,
        ) {
            (
                Some(nama),
                Some(barcode),
                Some(kategori_id),
                Some(satuan),
                Some(harga_jual),
                Some(harga_beli),
                Some(stok_awal),
                Some(stok_minimum),
            ) => Ok((
                DataProduk {
                    kategori_id,
                    barcode: Some(barcode),
                    nama,
                    satuan,
                    harga_jual,
                    harga_beli,
                    stok_minimum,
                },
                stok_awal,
            )),
            _ => Err(error),
        }
    }
}

/// Bilangan 0 sampai `MAKS_STOK`; isian kosong dianggap 0.
fn bilangan_opsional(teks: &str) -> Result<i32, String> {
    if teks.trim().is_empty() {
        Ok(0)
    } else {
        validasi::bilangan(teks, 0, MAKS_STOK)
    }
}

#[derive(Template)]
#[template(path = "produk/form.html")]
struct HalamanFormProduk {
    layout: Layout,
    /// URL tujuan form: `/produk` untuk tambah, `/produk/{id}` untuk ubah.
    aksi: String,
    baru: bool,
    stok_sekarang: Option<i32>,
    kategori: Vec<Kategori>,
    form: ProdukForm,
    error: ErrorForm,
}

/// `GET /produk/baru`
pub async fn form_baru(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
) -> Result<impl IntoResponse, AppError> {
    render(&HalamanFormProduk {
        layout: Layout::baru("Tambah produk", "produk", &pemilik),
        aksi: "/produk".to_string(),
        baru: true,
        stok_sekarang: None,
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form: ProdukForm {
            satuan: "pcs".to_string(),
            ..ProdukForm::default()
        },
        error: ErrorForm::default(),
    })
}

/// Mengubah error dari service menjadi error per field, jika memungkinkan.
fn error_ke_field(error: AppError) -> Result<Vec<ErrorField>, AppError> {
    match error {
        // Constraint UNIQUE di tabel produk hanya ada di barcode.
        AppError::Konflik(pesan) => Ok(vec![ErrorField::baru("barcode", pesan)]),
        // Foreign key yang mungkin dilanggar hanya kategori.
        AppError::Validasi(pesan) => Ok(vec![ErrorField::baru("kategori_id", pesan)]),
        lain => Err(lain),
    }
}

/// `POST /produk`
pub async fn buat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<ProdukForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok((data, stok_awal)) => {
            match services::produk::buat(&state.db, &data, stok_awal, pemilik.id).await {
                Ok(_) => return Ok(Redirect::to("/produk?pesan=produk-dibuat").into_response()),
                Err(e) => error_ke_field(e)?,
            }
        }
        Err(error) => error,
    };

    let html = render(&HalamanFormProduk {
        layout: Layout::baru("Tambah produk", "produk", &pemilik),
        aksi: "/produk".to_string(),
        baru: true,
        stok_sekarang: None,
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

/// `GET /produk/{id}/ubah`
pub async fn form_ubah(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let produk = services::produk::ambil(&state.db, id).await?;
    render(&HalamanFormProduk {
        layout: Layout::baru(format!("Ubah {}", produk.nama), "produk", &pemilik),
        aksi: format!("/produk/{id}"),
        baru: false,
        stok_sekarang: Some(produk.stok),
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form: ProdukForm::dari_produk(&produk),
        error: ErrorForm::default(),
    })
}

/// `POST /produk/{id}`: mengubah data produk tanpa menyentuh stok.
pub async fn ubah(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    Form(form): Form<ProdukForm>,
) -> Result<Response, AppError> {
    // Field stok_awal (jika ada yang mengirimnya) sengaja diabaikan.
    let error = match form.validasi() {
        Ok((data, _stok_awal_diabaikan)) => {
            match services::produk::ubah(&state.db, id, &data).await {
                Ok(()) => return Ok(Redirect::to("/produk?pesan=produk-diubah").into_response()),
                Err(e) => error_ke_field(e)?,
            }
        }
        Err(error) => error,
    };

    let produk = services::produk::ambil(&state.db, id).await?;
    let html = render(&HalamanFormProduk {
        layout: Layout::baru(format!("Ubah {}", produk.nama), "produk", &pemilik),
        aksi: format!("/produk/{id}"),
        baru: false,
        stok_sekarang: Some(produk.stok),
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

/// `POST /produk/{id}/aktif`
pub async fn atur_aktif(
    State(state): State<AppState>,
    Pemilik(_pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<AktifForm>,
) -> Result<Response, AppError> {
    let produk = services::produk::atur_aktif(&state.db, id, form.nilai()).await?;
    if adalah_htmx(&headers) {
        Ok(render(&BarisProduk {
            p: produk,
            boleh_kelola: true,
        })?
        .into_response())
    } else {
        Ok(Redirect::to("/produk?pesan=status-produk").into_response())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_sah() -> ProdukForm {
        ProdukForm {
            nama: "Mi instan goreng".to_string(),
            barcode: " 899000 ".to_string(),
            kategori_id: String::new(),
            satuan: "bungkus".to_string(),
            harga_jual: "Rp 3.500".to_string(),
            harga_beli: "2900".to_string(),
            stok_awal: "24".to_string(),
            stok_minimum: String::new(),
        }
    }

    #[test]
    fn form_sah_menghasilkan_data_bersih() {
        let (data, stok_awal) = form_sah().validasi().unwrap();
        assert_eq!(data.nama, "Mi instan goreng");
        assert_eq!(data.barcode.as_deref(), Some("899000"));
        assert_eq!(data.kategori_id, None);
        assert_eq!(data.harga_jual, 3500);
        assert_eq!(data.harga_beli, 2900);
        assert_eq!(data.stok_minimum, 0);
        assert_eq!(stok_awal, 24);
    }

    #[test]
    fn form_salah_menghasilkan_error_per_field() {
        let form = ProdukForm {
            nama: "  ".to_string(),
            harga_jual: "0".to_string(),
            harga_beli: "12,5".to_string(),
            stok_awal: "-3".to_string(),
            kategori_id: "abc".to_string(),
            ..form_sah()
        };
        let error = ErrorForm(form.validasi().unwrap_err());
        assert!(error.untuk("nama").is_some());
        assert!(error.untuk("harga_jual").is_some());
        assert!(error.untuk("harga_beli").is_some());
        assert!(error.untuk("stok_awal").is_some());
        assert!(error.untuk("kategori_id").is_some());
        assert!(error.untuk("satuan").is_none());
    }
}
```
<!-- /berkas -->

- **Satu handler, dua jenis jawaban.** `daftar` memeriksa `adalah_htmx(&headers)`.
  Request htmx dibalas `TabelProduk` (hanya `_tabel.html`), sedangkan request
  biasa dibalas halaman penuh. `daftar.html` meng-include `_tabel.html`, jadi
  tampilan keduanya tidak pernah berbeda. Header `Vary: HX-Request` mencegah
  browser menampilkan potongan tabel dari cache saat pengguna membuka URL yang
  sama secara penuh.
- **`ProdukForm`** menerima semua field sebagai `String` dengan
  `#[serde(default)]`. Field yang tidak dikirim, misalnya `stok_awal` di form
  ubah, menjadi string kosong, bukan error.
- **`validasi()`** memeriksa semua field, lalu mencocokkan hasilnya dengan satu
  `match` atas tuple delapan `Option`. Perhatikan `kategori_id` bertipe
  `Option<Option<i64>>`: lapisan luar berarti "isian valid atau tidak", lapisan
  dalam berarti "ada kategori atau tanpa kategori".
- **`error_ke_field`** mengubah `AppError::Konflik` dari service menjadi error di
  field `barcode`, satu-satunya kolom `UNIQUE` di tabel produk, sehingga pesan
  tampil tepat di bawah isiannya.
- Kasir boleh melihat daftar produk, tetapi tombol tambah dan ubah hanya muncul
  untuk pemilik (`boleh_kelola`). Handler pengubah tetap memakai extractor
  `Pemilik`; menyembunyikan tombol saja tidak cukup.
- Tes unit di bawah file menguji `ProdukForm::validasi` tanpa database dan tanpa
  HTTP.

## Langkah 7 — Router, menu, dan `AktifForm` bersama

Tombol aktif/nonaktif kini dipakai di dua tempat: pengguna dan produk. Struct
form-nya dipindahkan dari `routes/pengguna.rs` ke `routes/mod.rs` agar bisa
dipakai bersama.

**Ganti isi `src/routes/mod.rs`:**

<!-- beda: src/routes/mod.rs tahap-2..tahap-3 -->
```diff
@@ -18,7 +18,23 @@ pub mod auth;
 pub mod beranda;
 pub mod dasbor;
 pub mod kasir;
+pub mod kategori;
 pub mod pengguna;
+pub mod produk;
+
+/// Isian form tombol aktif/nonaktif yang dipakai beberapa halaman.
+#[derive(serde::Deserialize)]
+pub struct AktifForm {
+    /// Status tujuan: `true` untuk mengaktifkan, `false` untuk menonaktifkan.
+    /// Mengirim status tujuan (bukan "balikkan status") membuat klik ganda aman.
+    pub aktif: String,
+}
+
+impl AktifForm {
+    pub fn nilai(&self) -> bool {
+        self.aktif == "true"
+    }
+}
 
 /// Menyusun seluruh rute beserta middleware-nya.
 pub fn router(state: AppState) -> Router {
@@ -51,6 +67,15 @@ pub fn router(state: AppState) -> Router {
             "/pengguna/{id}/reset-password",
             post(pengguna::reset_password),
         )
+        // Tahap 3
+        .route("/produk", get(produk::daftar).post(produk::buat))
+        .route("/produk/baru", get(produk::form_baru))
+        .route("/produk/{id}/ubah", get(produk::form_ubah))
+        .route("/produk/{id}", post(produk::ubah))
+        .route("/produk/{id}/aktif", post(produk::atur_aktif))
+        .route("/kategori", get(kategori::daftar).post(kategori::buat))
+        .route("/kategori/{id}", post(kategori::ganti_nama))
+        .route("/kategori/{id}/hapus", post(kategori::hapus))
         .fallback(error::tidak_ditemukan)
         // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
         // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/mod.rs dari tahap-3 -->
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

Form mengirim status **tujuan** (`aktif=true` atau `aktif=false`), bukan
"balikkan status". Jika pengguna tidak sengaja mengeklik dua kali, hasilnya tetap
sama.

**Ganti isi `src/routes/pengguna.rs`:** hapus `AktifForm` lama dan pakai yang
dari `routes/mod.rs`.

<!-- beda: src/routes/pengguna.rs tahap-2..tahap-3 -->
```diff
@@ -10,6 +10,7 @@ use serde::Deserialize;
 use crate::auth::Pemilik;
 use crate::error::AppError;
 use crate::models::pengguna::{Pengguna, PenggunaLogin, Peran};
+use crate::routes::AktifForm;
 use crate::services;
 use crate::services::pengguna::PenggunaBaru;
 use crate::state::AppState;
@@ -147,12 +148,6 @@ pub async fn buat(
     Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
 }
 
-#[derive(Deserialize)]
-pub struct AktifForm {
-    /// `true` untuk mengaktifkan, `false` untuk menonaktifkan.
-    aktif: String,
-}
-
 /// `POST /pengguna/{id}/aktif`: htmx menerima baris baru, form biasa diarahkan ulang.
 pub async fn atur_aktif(
     State(state): State<AppState>,
@@ -161,8 +156,7 @@ pub async fn atur_aktif(
     headers: HeaderMap,
     Form(form): Form<AktifForm>,
 ) -> Result<Response, AppError> {
-    let aktif = form.aktif == "true";
-    let pengguna = services::pengguna::atur_aktif(&state.db, pemilik.id, id, aktif).await?;
+    let pengguna = services::pengguna::atur_aktif(&state.db, pemilik.id, id, form.nilai()).await?;
 
     if adalah_htmx(&headers) {
         Ok(render(&BarisPengguna {
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/pengguna.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/pengguna.rs dari tahap-3 -->
```rust
//! Kelola akun pengguna (khusus pemilik).

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::{Pengguna, PenggunaLogin, Peran};
use crate::routes::AktifForm;
use crate::services;
use crate::services::pengguna::PenggunaBaru;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, adalah_htmx, render};

#[derive(Template)]
#[template(path = "pengguna/daftar.html")]
struct HalamanDaftarPengguna {
    layout: Layout,
    pengguna: Vec<Pengguna>,
    pengguna_login_id: i64,
}

/// Satu baris tabel pengguna, dipakai ulang oleh respons htmx.
/// Nama field-nya sama dengan variabel yang dipakai `_baris.html`.
#[derive(Template)]
#[template(path = "pengguna/_baris.html")]
struct BarisPengguna {
    p: Pengguna,
    pengguna_login_id: i64,
}

#[derive(Template)]
#[template(path = "pengguna/form.html")]
struct HalamanFormPengguna {
    layout: Layout,
    form: PenggunaForm,
    error: ErrorForm,
}

async fn halaman_daftar(
    state: &AppState,
    pemilik: &PenggunaLogin,
    layout: Layout,
) -> Result<HalamanDaftarPengguna, AppError> {
    Ok(HalamanDaftarPengguna {
        layout,
        pengguna: services::pengguna::daftar(&state.db).await?,
        pengguna_login_id: pemilik.id,
    })
}

/// `GET /pengguna`
pub async fn daftar(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    let layout =
        Layout::baru("Pengguna", "pengguna", &pemilik).dengan_pesan(param.pesan.as_deref());
    render(&halaman_daftar(&state, &pemilik, layout).await?)
}

/// Isian form tambah pengguna, apa adanya dari browser.
#[derive(Debug, Default, Deserialize)]
pub struct PenggunaForm {
    username: String,
    nama: String,
    password: String,
    peran: String,
}

impl PenggunaForm {
    fn validasi(&self) -> Result<PenggunaBaru, Vec<ErrorField>> {
        let mut error = Vec::new();
        // `.map_err(...).ok()` mencatat error ke daftar lalu mengubah hasilnya
        // menjadi `Option`, sehingga semua field tetap diperiksa dan pengguna
        // melihat semua kesalahan sekaligus.
        let username = validasi::username(&self.username)
            .map_err(|p| error.push(ErrorField::baru("username", p)))
            .ok();
        let nama = validasi::teks_wajib(&self.nama, 100)
            .map_err(|p| error.push(ErrorField::baru("nama", p)))
            .ok();
        let password = validasi::password(&self.password)
            .map_err(|p| error.push(ErrorField::baru("password", p)))
            .ok();
        let peran = self
            .peran
            .parse::<Peran>()
            .map_err(|_| error.push(ErrorField::baru("peran", "Pilih peran")))
            .ok();

        match (username, nama, password, peran) {
            (Some(username), Some(nama), Some(password), Some(peran)) => Ok(PenggunaBaru {
                username,
                nama,
                password,
                peran,
            }),
            _ => Err(error),
        }
    }
}

/// `GET /pengguna/baru`
pub async fn form_baru(Pemilik(pemilik): Pemilik) -> Result<impl IntoResponse, AppError> {
    render(&HalamanFormPengguna {
        layout: Layout::baru("Tambah pengguna", "pengguna", &pemilik),
        form: PenggunaForm {
            peran: "kasir".to_string(),
            ..PenggunaForm::default()
        },
        error: ErrorForm::default(),
    })
}

/// `POST /pengguna`
pub async fn buat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<PenggunaForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok(data) => match services::pengguna::buat(&state.db, data).await {
            Ok(_) => return Ok(Redirect::to("/pengguna?pesan=pengguna-dibuat").into_response()),
            // Satu-satunya constraint UNIQUE di tabel ini adalah username.
            Err(AppError::Konflik(pesan)) => vec![ErrorField::baru("username", pesan)],
            Err(e) => return Err(e),
        },
        Err(error) => error,
    };

    // Password tidak dikembalikan ke form demi keamanan.
    let form = PenggunaForm {
        password: String::new(),
        ..form
    };
    let html = render(&HalamanFormPengguna {
        layout: Layout::baru("Tambah pengguna", "pengguna", &pemilik),
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

/// `POST /pengguna/{id}/aktif`: htmx menerima baris baru, form biasa diarahkan ulang.
pub async fn atur_aktif(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<AktifForm>,
) -> Result<Response, AppError> {
    let pengguna = services::pengguna::atur_aktif(&state.db, pemilik.id, id, form.nilai()).await?;

    if adalah_htmx(&headers) {
        Ok(render(&BarisPengguna {
            p: pengguna,
            pengguna_login_id: pemilik.id,
        })?
        .into_response())
    } else {
        Ok(Redirect::to("/pengguna?pesan=status-pengguna").into_response())
    }
}

#[derive(Deserialize)]
pub struct ResetPasswordForm {
    password_baru: String,
}

/// `POST /pengguna/{id}/reset-password`
pub async fn reset_password(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    Form(form): Form<ResetPasswordForm>,
) -> Result<Response, AppError> {
    match validasi::password(&form.password_baru) {
        Ok(password) => {
            services::pengguna::reset_password(&state.db, id, &password).await?;
            Ok(Redirect::to("/pengguna?pesan=password-direset").into_response())
        }
        Err(_) => {
            let layout = Layout::baru("Pengguna", "pengguna", &pemilik)
                .dengan_pesan_gagal("Password baru harus 8–128 karakter; password belum diubah.");
            let html = render(&halaman_daftar(&state, &pemilik, layout).await?)?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
        }
    }
}
```
<!-- /berkas -->

</details>

**Ganti isi `templates/komponen/nav.html`:** tambahkan menu Produk.

<!-- beda: templates/komponen/nav.html tahap-2..tahap-3 -->
```diff
@@ -9,6 +9,7 @@
       <li><a href="/dasbor" {% if layout.menu == "dasbor" %}aria-current="page"{% endif %}>Dasbor</a></li>
       {% endif %}
       <li><a href="/kasir" {% if layout.menu == "kasir" %}aria-current="page"{% endif %}>Kasir</a></li>
+      <li><a href="/produk" {% if layout.menu == "produk" %}aria-current="page"{% endif %}>Produk</a></li>
       {% if p.adalah_pemilik() %}
       <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
       {% endif %}
```
<!-- /beda -->

<!-- berkas: templates/komponen/nav.html dari tahap-3 -->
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

**Ganti isi `static/app.css`:**

<!-- beda: static/app.css tahap-2..tahap-3 -->
```diff
@@ -78,3 +78,7 @@ td button, td [role="button"] { margin: 0; padding: 0.2rem 0.6rem; font-size: 0.
 /* Form satu kolom yang tidak terlalu lebar. */
 .form-sempit, .kartu-login { max-width: 32rem; }
 .kartu-login { margin: 2rem auto; }
+.form-sedang { max-width: 44rem; }
+.aksi-baris { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 1rem; }
+td .aksi-baris { margin-bottom: 0; }
+nav.paginasi { justify-content: space-between; }
```
<!-- /beda -->

<!-- berkas: static/app.css dari tahap-3 -->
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
.keranjang-item { display: grid; grid-template-columns: 1fr auto; gap: 0.25rem 0.5rem; padding: 0.5rem 0; border-bottom: 1px solid var(--pico-muted-border-color); }
.keranjang-item .nama { grid-column: 1 / -1; }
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

Login sebagai pemilik, lalu:

1. Buka **Produk** → **Kelola kategori**, dan tambahkan kategori "Minuman".
2. **Tambah produk** dengan stok awal 10. Coba juga kirim form dengan nama dan
   harga kosong: semua pesan error tampil sekaligus.
3. Tambahkan produk kedua dengan barcode yang sama: pesan "Barcode sudah dipakai
   produk lain" tampil di bawah isian barcode.
4. Ketik di kotak cari: tabel diperbarui tanpa memuat ulang halaman, dan URL di
   browser ikut berubah.
5. Hapus kategori "Minuman": produknya menjadi "Tanpa kategori".

## Langkah 8 — Data demo

Mengisi 25 produk satu per satu lewat form cukup melelahkan. Skrip SQL berikut
mengisi data contoh.

**Buat `scripts/seed_demo.sql`:**

<!-- berkas: scripts/seed_demo.sql dari tahap-3 -->
```sql
-- Data demo: 5 kategori dan 25 produk warung beserta mutasi stok awalnya.
--
-- Jalankan SETELAH aplikasi pernah start sekali (akun pemilik sudah dibuat):
--   docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
--
-- Hanya untuk database yang belum punya produk; jika sudah ada, skrip berhenti.

\set ON_ERROR_STOP on

BEGIN;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pengguna WHERE peran = 'pemilik') THEN
        RAISE EXCEPTION 'Belum ada akun pemilik. Jalankan aplikasi sekali dulu (cargo run).';
    END IF;
    IF EXISTS (SELECT 1 FROM produk) THEN
        RAISE EXCEPTION 'Tabel produk sudah berisi data. Seed demo hanya untuk database kosong.';
    END IF;
END $$;

INSERT INTO kategori (nama) VALUES
    ('Makanan'),
    ('Minuman'),
    ('Sembako'),
    ('Kebutuhan Rumah'),
    ('Perawatan Diri');

-- Kolom: kategori, barcode, nama, satuan, harga jual, harga beli, stok, stok minimum.
-- Beberapa produk sengaja di bawah stok minimum agar halaman stok menipis berisi.
WITH data (nama_kategori, barcode, nama, satuan, harga_jual, harga_beli, stok, stok_minimum) AS (
    VALUES
    ('Makanan',         '8990000000011', 'Mi instan goreng',          'bungkus', 3500,  2900,  120, 24),
    ('Makanan',         '8990000000028', 'Mi instan kuah ayam',       'bungkus', 3200,  2650,  96,  24),
    ('Makanan',         '8990000000035', 'Biskuit kelapa 200 g',      'bungkus', 9500,  7800,  15,  10),
    ('Makanan',         NULL,            'Roti tawar',                'bungkus', 16000, 13500, 4,   5),
    ('Makanan',         NULL,            'Kacang tanah 100 g',        'bungkus', 6000,  4800,  30,  10),
    ('Makanan',         '8990000000042', 'Wafer cokelat',             'pcs',     2000,  1500,  48,  12),
    ('Minuman',         '8990000000059', 'Air mineral 600 ml',        'botol',   4000,  2800,  72,  24),
    ('Minuman',         '8990000000066', 'Air mineral 1,5 L',         'botol',   7000,  5200,  36,  12),
    ('Minuman',         '8990000000073', 'Teh kotak 250 ml',          'kotak',   4500,  3400,  40,  12),
    ('Minuman',         NULL,            'Kopi sachet',               'sachet',  1500,  1100,  150, 50),
    ('Minuman',         '8990000000080', 'Susu UHT 200 ml',           'kotak',   6500,  5300,  8,   12),
    ('Minuman',         NULL,            'Minuman isotonik 500 ml',   'botol',   8000,  6300,  20,  6),
    ('Sembako',         NULL,            'Beras 5 kg',                'karung',  78000, 72000, 10,  5),
    ('Sembako',         '8990000000097', 'Gula pasir 1 kg',           'bungkus', 18000, 16200, 3,   10),
    ('Sembako',         '8990000000103', 'Minyak goreng 1 L',         'botol',   21000, 19000, 14,  6),
    ('Sembako',         NULL,            'Telur ayam',                'butir',   2500,  2100,  90,  30),
    ('Sembako',         NULL,            'Tepung terigu 1 kg',        'bungkus', 14000, 12000, 12,  5),
    ('Sembako',         '8990000000110', 'Garam 250 g',               'bungkus', 3000,  2200,  25,  5),
    ('Kebutuhan Rumah', '8990000000127', 'Sabun cuci piring 400 ml',  'botol',   12000, 9800,  9,   4),
    ('Kebutuhan Rumah', NULL,            'Deterjen bubuk 800 g',      'bungkus', 24000, 20500, 6,   4),
    ('Kebutuhan Rumah', '8990000000134', 'Tisu wajah',                'pak',     13000, 10500, 2,   4),
    ('Kebutuhan Rumah', NULL,            'Korek api',                 'pcs',     1000,  700,   60,  20),
    ('Perawatan Diri',  '8990000000141', 'Sabun mandi batang',        'pcs',     4500,  3500,  30,  10),
    ('Perawatan Diri',  NULL,            'Sampo sachet',              'sachet',  1000,  750,   100, 40),
    ('Perawatan Diri',  '8990000000158', 'Pasta gigi 120 g',          'tube',    11000, 9000,  0,   5)
),
baru AS (
    INSERT INTO produk (kategori_id, barcode, nama, satuan, harga_jual, harga_beli, stok, stok_minimum)
    SELECT k.id, d.barcode, d.nama, d.satuan, d.harga_jual, d.harga_beli, d.stok, d.stok_minimum
    FROM data d
    JOIN kategori k ON k.nama = d.nama_kategori
    RETURNING id, stok
)
-- Stok awal dicatat sebagai mutasi, supaya stok = jumlah seluruh mutasi.
INSERT INTO mutasi_stok (produk_id, jenis, jumlah, stok_setelah, pengguna_id, catatan)
SELECT id, 'stok_awal', stok, stok,
       (SELECT id FROM pengguna WHERE peran = 'pemilik' ORDER BY id LIMIT 1),
       'Seed demo'
FROM baru
WHERE stok > 0;

COMMIT;

SELECT 'Seed demo selesai: ' || (SELECT COUNT(*) FROM produk) || ' produk, '
       || (SELECT COUNT(*) FROM kategori) || ' kategori.' AS hasil;
```
<!-- /berkas -->

- `\set ON_ERROR_STOP on` membuat `psql` berhenti di error pertama.
- Blok `DO $$ ... $$` memeriksa syarat lebih dulu: harus sudah ada akun pemilik
  (jalankan aplikasi sekali), dan tabel produk masih kosong.
- Satu `WITH ... INSERT ... RETURNING` memasukkan produk sekaligus mutasi
  `stok_awal`, sehingga invarian stok tetap terjaga.

Skrip ini menolak berjalan jika sudah ada produk. Untuk mencobanya di database
pengembangan yang sudah Anda isi di Langkah 7, kosongkan dulu databasenya
(seluruh data terhapus), jalankan aplikasi sekali agar akun pemilik dibuat, lalu
jalankan skripnya:

```bash
docker compose down -v
docker compose up -d db
cargo run          # tunggu sampai server berjalan, lalu Ctrl+C
docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
```

## Langkah 9 — Tes

**Ganti isi `tests/common/mod.rs`:**

<!-- beda: tests/common/mod.rs tahap-2..tahap-3 -->
```diff
@@ -16,6 +16,7 @@ use tower::ServiceExt;
 use kasir_umkm::config::Config;
 use kasir_umkm::models::pengguna::Peran;
 use kasir_umkm::services::pengguna::{self, PenggunaBaru};
+use kasir_umkm::services::produk::{self, DataProduk};
 use kasir_umkm::{AppState, buat_app};
 
 /// Konfigurasi untuk tes. `DATABASE_URL` tidak dipakai karena pool sudah
@@ -147,3 +148,49 @@ pub async fn masuk_sebagai(
     let cookie = login(app, username).await;
     (id, cookie)
 }
+
+/// Data produk sederhana untuk tes.
+pub fn data_produk(nama: &str, harga_jual: i64) -> DataProduk {
+    DataProduk {
+        kategori_id: None,
+        barcode: None,
+        nama: nama.to_string(),
+        satuan: "pcs".to_string(),
+        harga_jual,
+        harga_beli: harga_jual * 8 / 10,
+        stok_minimum: 0,
+    }
+}
+
+/// Membuat produk dengan stok awal tertentu, mengembalikan id-nya.
+pub async fn buat_produk(
+    db: &PgPool,
+    nama: &str,
+    harga_jual: i64,
+    stok: i32,
+    pengguna_id: i64,
+) -> i64 {
+    produk::buat(db, &data_produk(nama, harga_jual), stok, pengguna_id)
+        .await
+        .unwrap()
+}
+
+/// Stok produk saat ini langsung dari database.
+pub async fn stok_produk(db: &PgPool, produk_id: i64) -> i32 {
+    sqlx::query_scalar("SELECT stok FROM produk WHERE id = $1")
+        .bind(produk_id)
+        .fetch_one(db)
+        .await
+        .unwrap()
+}
+
+/// Jumlah seluruh mutasi stok sebuah produk (harus sama dengan stoknya).
+pub async fn total_mutasi(db: &PgPool, produk_id: i64) -> i64 {
+    sqlx::query_scalar(
+        "SELECT COALESCE(SUM(jumlah), 0)::BIGINT FROM mutasi_stok WHERE produk_id = $1",
+    )
+    .bind(produk_id)
+    .fetch_one(db)
+    .await
+    .unwrap()
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>tests/common/mod.rs</code> setelah diubah</summary>

<!-- berkas: tests/common/mod.rs dari tahap-3 -->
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
```
<!-- /berkas -->

</details>

**Buat `tests/produk.rs`:**

<!-- berkas: tests/produk.rs dari tahap-3 -->
```rust
//! Tes Tahap 3: kategori, produk, dan stok awal.

mod common;

use axum::http::StatusCode;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::stok::JenisMutasi;
use kasir_umkm::services::produk::{self, FilterKategori, FilterProduk, FilterStatus};
use kasir_umkm::services::stok;
use sqlx::PgPool;

fn filter(kata: &str) -> FilterProduk {
    FilterProduk {
        kata: kata.to_string(),
        kategori: FilterKategori::Semua,
        status: FilterStatus::Semua,
    }
}

#[sqlx::test]
async fn stok_awal_dicatat_sebagai_mutasi(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Mi instan goreng", 3500, 24, pemilik).await;

    assert_eq!(stok_produk(&db, id).await, 24);
    let mutasi: Vec<(String, i32, i32, i64)> = sqlx::query_as(
        "SELECT jenis, jumlah, stok_setelah, pengguna_id FROM mutasi_stok WHERE produk_id = $1",
    )
    .bind(id)
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(mutasi, vec![("stok_awal".to_string(), 24, 24, pemilik)]);
}

#[sqlx::test]
async fn stok_awal_nol_tidak_mencatat_mutasi(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Roti tawar", 16000, 0, pemilik).await;
    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mutasi_stok WHERE produk_id = $1")
        .bind(id)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);
}

#[sqlx::test]
async fn barcode_dipangkas_dan_kosong_menjadi_null(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("A", 1000);
    data.barcode = Some("   ".to_string());
    let a = produk::buat(&db, &data, 0, pemilik).await.unwrap();
    // Dua produk tanpa barcode boleh ada karena NULL tidak dianggap duplikat.
    data.nama = "B".to_string();
    let b = produk::buat(&db, &data, 0, pemilik).await.unwrap();
    data.nama = "C".to_string();
    data.barcode = Some(" 899123 ".to_string());
    let c = produk::buat(&db, &data, 0, pemilik).await.unwrap();

    for (id, harapan) in [(a, None), (b, None), (c, Some("899123".to_string()))] {
        let barcode: Option<String> =
            sqlx::query_scalar("SELECT barcode FROM produk WHERE id = $1")
                .bind(id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(barcode, harapan);
    }
}

#[sqlx::test]
async fn barcode_duplikat_menghasilkan_pesan_ramah(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("Air mineral", 4000);
    data.barcode = Some("8990001".to_string());
    produk::buat(&db, &data, 0, pemilik).await.unwrap();

    data.nama = "Produk lain".to_string();
    let hasil = produk::buat(&db, &data, 5, pemilik).await;
    assert!(
        matches!(hasil, Err(AppError::Konflik(pesan)) if pesan == "Barcode sudah dipakai produk lain")
    );

    // Lewat form, pesan tampil di bawah field barcode dan isian tetap ada.
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let body = "nama=Produk+lain&barcode=8990001&satuan=pcs&harga_jual=5000";
    let respons = kirim(&app, post_form("/produk", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Barcode sudah dipakai produk lain"));
    assert!(respons.body.contains("value=\"Produk lain\""));
}

#[sqlx::test]
async fn ubah_produk_tidak_mengubah_stok(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Gula pasir 1 kg", 18000, 10, pemilik).await;

    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    // Walaupun ada yang mengirim field stok, nilainya diabaikan.
    let body = "nama=Gula+pasir+1+kg&satuan=bungkus&harga_jual=19000&harga_beli=17000\
                &stok_minimum=5&stok_awal=999&stok=999";
    let respons = kirim(
        &app,
        post_form(&format!("/produk/{id}"), body, Some(&cookie)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let p = produk::ambil(&db, id).await.unwrap();
    assert_eq!(p.harga_jual, 19000);
    assert_eq!(p.satuan, "bungkus");
    assert_eq!(p.stok, 10);
    assert_eq!(total_mutasi(&db, id).await, 10);
}

#[sqlx::test]
async fn ubah_stok_menolak_stok_negatif_tanpa_mengubah_apa_pun(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Susu UHT", 6500, 3, pemilik).await;

    let mut tx = db.begin().await.unwrap();
    let hasil = stok::ubah_stok(&mut tx, id, -5, JenisMutasi::Penjualan, None, pemilik, "").await;
    assert!(matches!(hasil, Err(AppError::Konflik(pesan)) if pesan == "Stok Susu UHT tidak cukup"));
    tx.rollback().await.unwrap();

    assert_eq!(stok_produk(&db, id).await, 3);
    assert_eq!(total_mutasi(&db, id).await, 3);

    let mut tx = db.begin().await.unwrap();
    let hasil = stok::ubah_stok(&mut tx, id, 0, JenisMutasi::Masuk, None, pemilik, "").await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
}

#[sqlx::test]
async fn hapus_kategori_membuat_produk_tanpa_kategori(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kategori = produk::buat_kategori(&db, "Minuman").await.unwrap();
    let mut data = data_produk("Teh kotak", 4500);
    data.kategori_id = Some(kategori);
    let id = produk::buat(&db, &data, 0, pemilik).await.unwrap();
    assert_eq!(
        produk::ambil(&db, id).await.unwrap().label_kategori(),
        "Minuman"
    );

    produk::hapus_kategori(&db, kategori).await.unwrap();
    let p = produk::ambil(&db, id).await.unwrap();
    assert_eq!(p.kategori_id, None);
    assert_eq!(p.label_kategori(), "Tanpa kategori");
}

#[sqlx::test]
async fn nama_kategori_harus_unik(db: PgPool) {
    produk::buat_kategori(&db, "Sembako").await.unwrap();
    let hasil = produk::buat_kategori(&db, "Sembako").await;
    assert!(matches!(hasil, Err(AppError::Konflik(_))));

    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let respons = kirim(&app, post_form("/kategori", "nama=Sembako", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Kategori dengan nama itu sudah ada"));

    let respons = kirim(&app, post_form("/kategori", "nama=Minuman", Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/kategori?pesan=kategori-dibuat")
    );
}

#[sqlx::test]
async fn pencarian_produk_dengan_filter(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let minuman = produk::buat_kategori(&db, "Minuman").await.unwrap();
    let mut data = data_produk("Air mineral 600 ml", 4000);
    data.kategori_id = Some(minuman);
    data.barcode = Some("8990059".to_string());
    produk::buat(&db, &data, 0, pemilik).await.unwrap();
    buat_produk(&db, "Mi instan goreng", 3500, 0, pemilik).await;
    let nonaktif = buat_produk(&db, "Mi instan kuah", 3200, 0, pemilik).await;
    produk::atur_aktif(&db, nonaktif, false).await.unwrap();

    let nama = |hasil: kasir_umkm::models::Halaman<kasir_umkm::models::produk::Produk>| {
        hasil.isi.into_iter().map(|p| p.nama).collect::<Vec<_>>()
    };

    assert_eq!(
        nama(produk::cari(&db, &filter("MI INSTAN"), 1).await.unwrap()).len(),
        2
    );
    assert_eq!(
        nama(produk::cari(&db, &filter("8990059"), 1).await.unwrap()),
        vec!["Air mineral 600 ml"]
    );

    let mut f = filter("");
    f.kategori = FilterKategori::Id(minuman);
    assert_eq!(
        nama(produk::cari(&db, &f, 1).await.unwrap()),
        vec!["Air mineral 600 ml"]
    );
    f.kategori = FilterKategori::TanpaKategori;
    assert_eq!(nama(produk::cari(&db, &f, 1).await.unwrap()).len(), 2);

    let mut f = filter("mi instan");
    f.status = FilterStatus::Aktif;
    assert_eq!(
        nama(produk::cari(&db, &f, 1).await.unwrap()),
        vec!["Mi instan goreng"]
    );
    f.status = FilterStatus::Nonaktif;
    assert_eq!(
        nama(produk::cari(&db, &f, 1).await.unwrap()),
        vec!["Mi instan kuah"]
    );

    // Karakter khusus ILIKE dicari apa adanya, bukan sebagai wildcard.
    assert!(
        produk::cari(&db, &filter("%"), 1)
            .await
            .unwrap()
            .isi
            .is_empty()
    );
}

#[sqlx::test]
async fn daftar_produk_dipaginasi_50_baris(db: PgPool) {
    buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    for i in 0..51 {
        sqlx::query("INSERT INTO produk (nama, harga_jual) VALUES ($1, 1000)")
            .bind(format!("Produk {i:02}"))
            .execute(&db)
            .await
            .unwrap();
    }
    let hal1 = produk::cari(&db, &filter(""), 1).await.unwrap();
    assert_eq!(hal1.isi.len(), 50);
    assert!(hal1.ada_berikutnya);
    let hal2 = produk::cari(&db, &filter(""), 2).await.unwrap();
    assert_eq!(hal2.isi.len(), 1);
    assert!(!hal2.ada_berikutnya);

    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let respons = kirim(&app, get_dengan("/produk", &cookie)).await;
    // Askama meng-escape `&` di atribut HTML menjadi `&#38;`.
    assert!(respons.body.contains("/produk?status=aktif&#38;hal=2"));
}

#[sqlx::test]
async fn pencarian_htmx_mengirim_tabel_saja(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    buat_produk(&db, "Kopi sachet", 1500, 10, pemilik).await;
    buat_produk(&db, "Teh kotak", 4500, 10, pemilik).await;

    let penuh = kirim(&app, get_dengan("/produk?q=kopi", &cookie)).await;
    assert!(penuh.body.contains("<html"));
    assert!(penuh.body.contains("Kopi sachet"));
    assert!(!penuh.body.contains("Teh kotak"));

    let sebagian = kirim(&app, htmx(get_dengan("/produk?q=kopi", &cookie))).await;
    assert_eq!(sebagian.status, StatusCode::OK);
    assert!(!sebagian.body.contains("<html"));
    assert!(sebagian.body.contains("Kopi sachet"));
    assert_eq!(sebagian.header("vary"), Some("HX-Request"));
}

#[sqlx::test]
async fn kasir_hanya_bisa_melihat_produk(db: PgPool) {
    let app = app_tes(db.clone());
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Kopi sachet", 1500, 10, pemilik).await;
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/produk", &cookie)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Kopi sachet"));
    assert!(!respons.body.contains("Tambah produk"));
    assert!(
        !respons.body.contains("Harga beli"),
        "harga modal tidak tampil untuk kasir"
    );

    for uri in ["/produk/baru", &format!("/produk/{id}/ubah"), "/kategori"] {
        let respons = kirim(&app, get_dengan(uri, &cookie)).await;
        assert_eq!(respons.status, StatusCode::FORBIDDEN, "{uri}");
    }
    let respons = kirim(
        &app,
        post_form("/produk", "nama=x&satuan=pcs&harga_jual=1", Some(&cookie)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
    let respons = kirim(
        &app,
        post_form(&format!("/produk/{id}/aktif"), "aktif=false", Some(&cookie)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn nonaktifkan_produk_lewat_htmx(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Korek api", 1000, 10, pemilik).await;

    let uri = format!("/produk/{id}/aktif");
    let respons = kirim(&app, htmx(post_form(&uri, "aktif=false", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.trim_start().starts_with("<tr"));
    assert!(respons.body.contains("badge-nonaktif"));
    assert!(!produk::ambil(&db, id).await.unwrap().aktif);
}

#[sqlx::test]
async fn form_produk_menampilkan_error_per_field(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let body = "nama=&satuan=pcs&harga_jual=abc&stok_awal=-1";
    let respons = kirim(&app, post_form("/produk", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Wajib diisi"));
    assert!(respons.body.contains("Harus berupa angka"));
    assert!(respons.body.contains("value=\"abc\""));
}
```
<!-- /berkas -->

Tes-tes ini memeriksa aturan bisnis: stok awal tercatat sebagai mutasi, barcode
kosong menjadi `NULL`, barcode ganda ditolak dengan pesan ramah, mengubah produk
tidak mengubah stok, `ubah_stok` menolak stok negatif, menghapus kategori membuat
produknya tanpa kategori, pencarian dan paginasi, jawaban htmx berupa tabel saja,
dan kasir hanya bisa melihat produk.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Tes library `27 passed` (termasuk tes `ProdukForm` di `routes/produk.rs`), dan
`tests/produk.rs` `14 passed`. Tes `auth`, `fondasi`, dan `pengguna` dari tahap
sebelumnya tetap lulus.

## Langkah 10 — Pemeriksaan wajib dan commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git commit -m "Tahap 3: kategori dan produk"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-3` seperti di Langkah 10 bab B1.

<!-- cocokkan: tahap-3 -->

## Kesalahan umum

- **`mismatched types: expected &mut PgConnection, found &mut Transaction`**:
  di fungsi yang menerima `tx: &mut Transaction`, tulis `&mut **tx`.
- **Tes pencarian "mi" juga menemukan "Air mineral"**: `ILIKE '%mi%'` mencocokkan
  bagian kata mana pun. Pakai kata kunci yang lebih spesifik.
- **`&` di URL tampil sebagai `&#38;` di HTML**: itu benar. Askama meng-escape
  atribut HTML, dan browser mengubahnya kembali menjadi `&` saat membuka tautan.
- **`duplicate key value violates unique constraint` tampil sebagai error 500**:
  pelanggaran belum diterjemahkan. Bungkus query dengan
  `.map_err(terjemahkan_error)`.
- **`seed_demo.sql` gagal dengan "Belum ada akun pemilik"**: jalankan aplikasi
  sekali dulu agar akun pemilik dibuat dari `.env`.
- **Clippy `too_many_arguments`** muncul di fungsi dengan lebih dari 7 parameter.
  `ubah_stok` punya tepat 7.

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
