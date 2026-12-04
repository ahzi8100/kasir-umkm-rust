# B2 — Pengguna, login, dan hak akses (tag `tahap-2`)

Di tahap ini aplikasi mulai tahu siapa penggunanya. Hanya akun terdaftar yang
bisa masuk, pemilik dan kasir melihat menu berbeda, dan setiap handler bisa
meminta "pengguna yang sedang login" cukup dengan menambah satu parameter.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Enum dan `match` | `Peran`, `login()` | [A5](A05-struct-dan-enum.md), [A3](A03-fungsi-dan-alur.md) |
| `Option` | `pengguna_dari_token` → `Option<PenggunaLogin>` | [A5](A05-struct-dan-enum.md) |
| Trait dan implementasinya | `FromRequestParts`, `FromStr`, `TryFrom`, `Display` | [A8](A08-trait-dan-generic.md) |
| Closure dan `spawn_blocking` | `hash_password` | [A7](A07-koleksi-dan-iterator.md), [A11](A11-async-dan-konkurensi.md) |
| Ownership saat data pindah thread (`move`) | `hash_password(password: String)` | [A4](A04-ownership.md), [A11](A11-async-dan-konkurensi.md) |
| `tokio::spawn` | `bersihkan_sesi_berkala` di `main.rs` | [A11](A11-async-dan-konkurensi.md) |
| Newtype | `Pemilik(pub PenggunaLogin)`, `ErrorForm` | [A5](A05-struct-dan-enum.md) |

Cookie, form HTML, dan metode POST dijelaskan di
[A13 — Dasar web](A13-dasar-web.md).

## Cara 1: mencoba hasil akhirnya dari tag

```bash
git checkout tahap-2
cargo run
```

1. Saat start pertama dengan database kosong, log menampilkan peringatan
   `akun pemilik pertama dibuat dari .env`. Start berikutnya tidak membuatnya
   lagi.
2. `http://localhost:3000` mengarah ke `/login`. Masuk dengan `PEMILIK_USERNAME`
   dan `PEMILIK_PASSWORD` dari `.env`, lalu Anda diarahkan ke `/dasbor`.
3. Buka **Pengguna** → **Tambah pengguna**, lalu buat akun kasir.
4. Di jendela privat, login sebagai kasir; Anda diarahkan ke `/kasir`. Buka
   `/pengguna`: halaman 403.
5. Sebagai pemilik, nonaktifkan kasir itu. Refresh jendela kasir: kembali ke
   halaman login.

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B1](B01-fondasi.md).
Aturan membaca langkah (Buat, Ganti isi, Periksa) dijelaskan di bagian
"Sebelum mulai" bab B1.

Jika ingin mulai dari bab ini tanpa mengerjakan B1, buat folder proyek dari tag
`tahap-1`:

```bash
mkdir kasir-umkm && cd kasir-umkm
git -C "$REPO" archive tahap-1 | tar -x
rm -rf docs latihan-rust CLAUDE.md README.md
cp .env.example .env
git init && git add -A && git commit -m "Tahap 1 dari tag"
```

Pastikan database menyala (`docker compose up -d db`) dan `cargo test` lolos
sebelum mulai.

## Langkah 1 — Migrasi tabel `pengguna` dan `sesi`

**Buat `migrations/0002_pengguna_sesi.sql`:**

<!-- berkas: migrations/0002_pengguna_sesi.sql dari tahap-2 -->
```sql
-- Akun pengguna (pemilik dan kasir) dan sesi login yang aktif.
CREATE TABLE pengguna (
    id            BIGSERIAL PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,   -- huruf kecil, 3–32 karakter [a-z0-9_.]
    nama          TEXT NOT NULL,
    password_hash TEXT NOT NULL,          -- string PHC argon2
    peran         TEXT NOT NULL CHECK (peran IN ('pemilik', 'kasir')),
    aktif         BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE sesi (
    token_hash       TEXT PRIMARY KEY,    -- hex SHA-256 dari token di cookie
    pengguna_id      BIGINT NOT NULL REFERENCES pengguna (id) ON DELETE CASCADE,
    kedaluwarsa_pada TIMESTAMPTZ NOT NULL,
    dibuat_pada      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_sesi_pengguna ON sesi (pengguna_id);
```
<!-- /berkas -->

- `password_hash`: password tidak pernah disimpan apa adanya. Yang disimpan
  adalah hash argon2, yang tidak bisa dibalik menjadi password.
- `peran` bertipe `TEXT` dengan `CHECK`, sehingga database hanya menerima
  `pemilik` atau `kasir`.
- Tabel `sesi` mencatat siapa yang sedang login. `token_hash` adalah hash dari
  token acak di cookie browser. `ON DELETE CASCADE` ikut menghapus sesi jika
  penggunanya dihapus.

Jangan ubah `0001_pengaturan.sql`. Migrasi yang sudah pernah dijalankan tidak
boleh diubah; perubahan selalu lewat file baru.

## Langkah 2 — Model `Pengguna` dan enum `Peran`

**Ganti isi `src/models/mod.rs`.** Perubahannya:

<!-- beda: src/models/mod.rs tahap-1..tahap-2 -->
```diff
@@ -1,3 +1,9 @@
 //! Struct data dan enum yang dipakai lapisan `routes` dan `services`.
 
 pub mod pengaturan;
+pub mod pengguna;
+
+/// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
+#[derive(Debug, thiserror::Error)]
+#[error("nilai tidak dikenal: {0}")]
+pub struct NilaiTidakDikenal(pub String);
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/models/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/models/mod.rs dari tahap-2 -->
```rust
//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod pengaturan;
pub mod pengguna;

/// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
#[derive(Debug, thiserror::Error)]
#[error("nilai tidak dikenal: {0}")]
pub struct NilaiTidakDikenal(pub String);
```
<!-- /berkas -->

</details>

`NilaiTidakDikenal` adalah error untuk teks yang tidak cocok dengan varian enum
mana pun, misalnya kolom `peran` berisi `admin`. Struct ini berbentuk *tuple
struct* dengan satu field (`pub String`), dan dipakai ulang oleh enum lain di
tahap-tahap berikutnya.

**Buat `src/models/pengguna.rs`:**

<!-- berkas: src/models/pengguna.rs dari tahap-2 -->
```rust
//! Data pengguna dan peran.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::NilaiTidakDikenal;

/// Peran pengguna. Di database disimpan sebagai `TEXT` (`pemilik` atau `kasir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peran {
    Pemilik,
    Kasir,
}

impl Peran {
    /// Teks yang disimpan di database dan dipakai di form.
    pub fn as_str(&self) -> &'static str {
        match self {
            Peran::Pemilik => "pemilik",
            Peran::Kasir => "kasir",
        }
    }
}

/// `Display` menentukan tampilan `{{ peran }}` di template.
impl fmt::Display for Peran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Peran::Pemilik => "Pemilik",
            Peran::Kasir => "Kasir",
        };
        f.write_str(label)
    }
}

impl FromStr for Peran {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        match teks {
            "pemilik" => Ok(Peran::Pemilik),
            "kasir" => Ok(Peran::Kasir),
            lain => Err(NilaiTidakDikenal(lain.to_string())),
        }
    }
}

/// Dipakai sqlx lewat atribut `#[sqlx(try_from = "String")]`: kolom dibaca
/// sebagai `String`, lalu diubah menjadi `Peran`.
impl TryFrom<String> for Peran {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Akun pengguna untuk ditampilkan. Hash password sengaja tidak ikut.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Pengguna {
    pub id: i64,
    pub username: String,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub peran: Peran,
    pub aktif: bool,
    pub dibuat_pada: DateTime<Utc>,
}

/// Pengguna yang sedang login, hasil pemeriksaan cookie sesi.
///
/// Struct ini juga menjadi *extractor* axum (lihat `src/auth/mod.rs`):
/// handler yang menerima `PenggunaLogin` otomatis menolak tamu.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PenggunaLogin {
    pub id: i64,
    pub username: String,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub peran: Peran,
}

impl PenggunaLogin {
    pub fn adalah_pemilik(&self) -> bool {
        self.peran == Peran::Pemilik
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peran_bolak_balik_dari_teks() {
        for peran in [Peran::Pemilik, Peran::Kasir] {
            assert_eq!(peran.as_str().parse::<Peran>().unwrap(), peran);
        }
        assert!("admin".parse::<Peran>().is_err());
        assert_eq!(Peran::Kasir.to_string(), "Kasir");
    }
}
```
<!-- /berkas -->

Kolom `peran` di database bertipe `TEXT`. Di Rust kita mau enum, supaya compiler
memaksa kita menangani setiap peran. Jembatannya:

- `as_str()` mengubah enum menjadi teks untuk ditulis ke database.
- `FromStr` mengubah teks menjadi enum, misalnya `"kasir".parse::<Peran>()`.
- `TryFrom<String>` memakai `FromStr` itu. sqlx membutuhkannya untuk atribut
  `#[sqlx(try_from = "String")]`: "baca kolom sebagai `String`, lalu ubah dengan
  `Peran::try_from`".
- `Display` menentukan tampilan untuk pengguna (`Pemilik`, `Kasir`).
- Ada dua struct: `Pengguna` berisi semua kolom untuk halaman kelola pengguna,
  sedangkan `PenggunaLogin` hanya berisi yang perlu diketahui setiap request.
  Tidak ada struct yang menyimpan `password_hash` lebih lama dari perlu.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `10 passed`: satu tes baru `peran_bolak_balik_dari_teks`.

## Langkah 3 — Validasi form

Setiap form di aplikasi mengikuti pola yang sama: field diterima sebagai
`String`, lalu fungsi `validasi()` mengubahnya menjadi data bersih atau daftar
error per field. Alat bantunya ada di `src/util/validasi.rs`.

**Ganti isi `src/util/mod.rs`:** tambahkan `pub mod validasi;`.

<!-- beda: src/util/mod.rs tahap-1..tahap-2 -->
```diff
@@ -1,4 +1,5 @@
 //! Fungsi bantu kecil yang dipakai banyak bagian aplikasi.
 
 pub mod rupiah;
+pub mod validasi;
 pub mod waktu;
```
<!-- /beda -->

<!-- berkas: src/util/mod.rs dari tahap-2 -->
```rust
//! Fungsi bantu kecil yang dipakai banyak bagian aplikasi.

pub mod rupiah;
pub mod validasi;
pub mod waktu;
```
<!-- /berkas -->

**Buat `src/util/validasi.rs`:**

<!-- berkas: src/util/validasi.rs dari tahap-2 -->
```rust
//! Alat bantu validasi form.
//!
//! Pola yang dipakai di seluruh aplikasi: field form diterima sebagai `String`
//! dalam struct `...Form`, lalu fungsi `validasi()` mengubahnya menjadi data
//! bersih atau daftar error per field (`Vec<ErrorField>`).

use crate::util::rupiah::parse_rupiah;

/// Satu pesan error untuk satu field form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorField {
    /// Nama field, sama dengan atribut `name` di HTML.
    pub field: &'static str,
    pub pesan: String,
}

impl ErrorField {
    pub fn baru(field: &'static str, pesan: impl Into<String>) -> ErrorField {
        ErrorField {
            field,
            pesan: pesan.into(),
        }
    }
}

/// Kumpulan error untuk ditampilkan di template.
///
/// Template butuh cara mudah bertanya "apa error untuk field ini?", jadi daftar
/// error dibungkus struct kecil dengan method `untuk()`.
#[derive(Debug, Clone, Default)]
pub struct ErrorForm(pub Vec<ErrorField>);

impl ErrorForm {
    /// Pesan error pertama untuk field tertentu, jika ada.
    pub fn untuk(&self, field: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|e| e.field == field)
            .map(|e| e.pesan.as_str())
    }

    pub fn kosong(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<Vec<ErrorField>> for ErrorForm {
    fn from(daftar: Vec<ErrorField>) -> ErrorForm {
        ErrorForm(daftar)
    }
}

/// Isian teks wajib: dipangkas spasinya, tidak boleh kosong, dan dibatasi panjangnya.
pub fn teks_wajib(nilai: &str, maks: usize) -> Result<String, String> {
    let nilai = nilai.trim();
    if nilai.is_empty() {
        return Err("Wajib diisi".to_string());
    }
    if nilai.chars().count() > maks {
        return Err(format!("Maksimal {maks} karakter"));
    }
    Ok(nilai.to_string())
}

/// Isian teks opsional: boleh kosong, dibatasi panjangnya.
pub fn teks_opsional(nilai: &str, maks: usize) -> Result<String, String> {
    let nilai = nilai.trim();
    if nilai.chars().count() > maks {
        return Err(format!("Maksimal {maks} karakter"));
    }
    Ok(nilai.to_string())
}

/// Username: huruf kecil `[a-z0-9_.]`, 3–32 karakter.
///
/// Huruf besar otomatis diubah menjadi huruf kecil agar "Budi" dan "budi"
/// dianggap sama.
pub fn username(nilai: &str) -> Result<String, String> {
    let nilai = nilai.trim().to_lowercase();
    let panjang = nilai.chars().count();
    if !(3..=32).contains(&panjang) {
        return Err("Username harus 3–32 karakter".to_string());
    }
    let karakter_sah = nilai
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
    if !karakter_sah {
        return Err("Username hanya boleh huruf kecil, angka, titik, dan garis bawah".to_string());
    }
    Ok(nilai)
}

/// Password minimal 8 karakter (dan maksimal 128 agar hashing tidak disalahgunakan).
pub fn password(nilai: &str) -> Result<String, String> {
    let panjang = nilai.chars().count();
    if panjang < 8 {
        return Err("Password minimal 8 karakter".to_string());
    }
    if panjang > 128 {
        return Err("Password maksimal 128 karakter".to_string());
    }
    Ok(nilai.to_string())
}

/// Bilangan bulat dalam rentang `min..=maks`, misalnya stok atau jumlah.
pub fn bilangan(nilai: &str, min: i32, maks: i32) -> Result<i32, String> {
    let nilai = nilai.trim();
    if nilai.is_empty() {
        return Err("Wajib diisi".to_string());
    }
    let angka: i64 = nilai
        .replace('.', "")
        .parse()
        .map_err(|_| "Harus berupa bilangan bulat".to_string())?;
    if angka < i64::from(min) || angka > i64::from(maks) {
        return Err(format!("Harus antara {min} dan {maks}"));
    }
    // Aman: angka sudah pasti di dalam rentang i32.
    i32::try_from(angka).map_err(|_| "Angka terlalu besar".to_string())
}

/// Nilai uang dalam Rupiah utuh, dengan batas atas.
pub fn uang(nilai: &str, maks: i64) -> Result<i64, String> {
    let rupiah = parse_rupiah(nilai).map_err(|e| e.to_string())?;
    if rupiah > maks {
        return Err("Nilainya terlalu besar".to_string());
    }
    Ok(rupiah)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_sesuai_aturan() {
        assert_eq!(username("  Budi_01 "), Ok("budi_01".to_string()));
        assert_eq!(username("kasir.pagi"), Ok("kasir.pagi".to_string()));
        assert!(username("ab").is_err());
        assert!(username(&"a".repeat(33)).is_err());
        assert!(username("budi santoso").is_err());
        assert!(username("budi-01").is_err());
    }

    #[test]
    fn password_minimal_delapan_karakter() {
        assert!(password("1234567").is_err());
        assert!(password("12345678").is_ok());
    }

    #[test]
    fn bilangan_dalam_rentang() {
        assert_eq!(bilangan("10", 0, 100), Ok(10));
        assert_eq!(bilangan("1.000", 0, 100_000), Ok(1000));
        assert!(bilangan("-1", 0, 100).is_err());
        assert!(bilangan("abc", 0, 100).is_err());
        assert!(bilangan("", 0, 100).is_err());
        assert!(bilangan("99999999999", 0, 100).is_err());
    }

    #[test]
    fn error_form_mencari_pesan_per_field() {
        let error = ErrorForm(vec![ErrorField::baru("nama", "Wajib diisi")]);
        assert_eq!(error.untuk("nama"), Some("Wajib diisi"));
        assert_eq!(error.untuk("barcode"), None);
        assert!(!error.kosong());
    }
}
```
<!-- /berkas -->

- `ErrorField` menyimpan nama field dan pesannya. `ErrorForm` adalah *newtype*:
  struct yang hanya membungkus `Vec<ErrorField>`, supaya bisa diberi method
  sendiri seperti `untuk("username")`.
- Setiap fungsi validasi mengembalikan `Result<T, String>`: nilai bersih, atau
  pesan untuk pengguna.
- `uang` memakai `parse_rupiah` dari Tahap 1, jadi aturan membaca uang hanya
  ditulis sekali.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `14 passed`.

## Langkah 4 — Service pengguna dan autentikasi

**Ganti isi `Cargo.toml`:** tambahkan `argon2` dan dua bagian `[profile...]` di
akhir file.

<!-- berkas: Cargo.toml manual -->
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
chrono = "0.4.45"
chrono-tz = "0.10.4"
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

Salin `Cargo.lock` dari tag tahap ini. Mulai B2, ganti `tahap-1` di perintahnya
dengan nomor tahap bab yang sedang dikerjakan:

```bash
git -C "$REPO" show tahap-2:Cargo.lock > Cargo.lock
```

<!-- salin: Cargo.lock dari tahap-2 -->

**Ganti isi `src/services/mod.rs`:**

<!-- beda: src/services/mod.rs tahap-1..tahap-2 -->
```diff
@@ -5,10 +5,23 @@
 
 use sqlx::PgPool;
 
+pub mod auth;
 pub mod pengaturan;
+pub mod pengguna;
 
 /// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
 pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
     sqlx::query("SELECT 1").execute(db).await?;
     Ok(())
 }
+
+/// `true` jika error berasal dari pelanggaran constraint `UNIQUE`.
+///
+/// Validasi di Rust adalah lapisan utama; constraint database adalah pengaman
+/// terakhir. Pelanggaran `UNIQUE` diterjemahkan menjadi pesan ramah oleh
+/// service yang memanggil fungsi ini.
+pub fn adalah_pelanggaran_unik(error: &sqlx::Error) -> bool {
+    error
+        .as_database_error()
+        .is_some_and(|e| e.is_unique_violation())
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/services/mod.rs dari tahap-2 -->
```rust
//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod auth;
pub mod pengaturan;
pub mod pengguna;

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
```
<!-- /berkas -->

</details>

`adalah_pelanggaran_unik` mengenali error dari constraint `UNIQUE`, misalnya
username yang sudah dipakai. Validasi di Rust tetap lapisan utama; constraint
database adalah pengaman terakhir jika dua orang mendaftarkan username yang sama
pada detik yang sama.

**Buat `src/services/pengguna.rs`:**

<!-- berkas: src/services/pengguna.rs dari tahap-2 -->
```rust
//! Kelola akun pengguna oleh pemilik: daftar, tambah, aktif/nonaktif, reset password.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::{Pengguna, Peran};
use crate::services::{adalah_pelanggaran_unik, auth};

/// Data akun baru yang sudah divalidasi.
pub struct PenggunaBaru {
    pub username: String,
    pub nama: String,
    pub password: String,
    pub peran: Peran,
}

/// Semua akun, pemilik dulu lalu kasir, masing-masing urut username.
pub async fn daftar(db: &PgPool) -> Result<Vec<Pengguna>, AppError> {
    let daftar = sqlx::query_as::<_, Pengguna>(
        "SELECT id, username, nama, peran, aktif, dibuat_pada
         FROM pengguna ORDER BY peran DESC, username",
    )
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

pub async fn ambil(db: &PgPool, id: i64) -> Result<Pengguna, AppError> {
    sqlx::query_as::<_, Pengguna>(
        "SELECT id, username, nama, peran, aktif, dibuat_pada FROM pengguna WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::TidakDitemukan)
}

/// Membuat akun baru. Username yang sudah dipakai menghasilkan `Konflik`.
pub async fn buat(db: &PgPool, data: PenggunaBaru) -> Result<i64, AppError> {
    let hash = auth::hash_password(data.password).await?;
    let hasil = sqlx::query_scalar::<_, i64>(
        "INSERT INTO pengguna (username, nama, password_hash, peran)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(&data.username)
    .bind(&data.nama)
    .bind(hash)
    .bind(data.peran.as_str())
    .fetch_one(db)
    .await;

    match hasil {
        Ok(id) => Ok(id),
        Err(e) if adalah_pelanggaran_unik(&e) => {
            Err(AppError::Konflik("Username sudah dipakai".to_string()))
        }
        Err(e) => Err(e.into()),
    }
}

/// Mengaktifkan atau menonaktifkan akun.
///
/// Aturan: pemilik tidak bisa menonaktifkan dirinya sendiri, harus selalu ada
/// minimal satu pemilik aktif, dan akun yang dinonaktifkan langsung kehilangan
/// semua sesinya.
pub async fn atur_aktif(
    db: &PgPool,
    pelaku_id: i64,
    target_id: i64,
    aktif: bool,
) -> Result<Pengguna, AppError> {
    if pelaku_id == target_id && !aktif {
        return Err(AppError::Konflik(
            "Anda tidak bisa menonaktifkan akun sendiri".to_string(),
        ));
    }

    let mut tx = db.begin().await?;

    let target = sqlx::query_as::<_, Pengguna>(
        "SELECT id, username, nama, peran, aktif, dibuat_pada
         FROM pengguna WHERE id = $1 FOR UPDATE",
    )
    .bind(target_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::TidakDitemukan)?;

    if !aktif && target.aktif && target.peran == Peran::Pemilik {
        // Kunci semua baris pemilik aktif, supaya dua permintaan bersamaan
        // tidak sama-sama lolos lalu menyisakan nol pemilik aktif.
        let pemilik_aktif: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM pengguna WHERE peran = 'pemilik' AND aktif FOR UPDATE",
        )
        .fetch_all(&mut *tx)
        .await?;
        if pemilik_aktif.len() <= 1 {
            return Err(AppError::Konflik(
                "Harus selalu ada minimal satu pemilik aktif".to_string(),
            ));
        }
    }

    let diperbarui = sqlx::query_as::<_, Pengguna>(
        "UPDATE pengguna SET aktif = $1 WHERE id = $2
         RETURNING id, username, nama, peran, aktif, dibuat_pada",
    )
    .bind(aktif)
    .bind(target_id)
    .fetch_one(&mut *tx)
    .await?;

    if !aktif {
        sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(diperbarui)
}

/// Pemilik mengatur password baru untuk akun lain. Semua sesi akun itu dihapus.
pub async fn reset_password(
    db: &PgPool,
    target_id: i64,
    password_baru: &str,
) -> Result<(), AppError> {
    let hash = auth::hash_password(password_baru.to_string()).await?;

    let mut tx = db.begin().await?;
    let hasil = sqlx::query("UPDATE pengguna SET password_hash = $1 WHERE id = $2")
        .bind(hash)
        .bind(target_id)
        .execute(&mut *tx)
        .await?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1")
        .bind(target_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
```
<!-- /berkas -->

Perhatikan bahwa service menerima data yang **sudah divalidasi**
(`PenggunaBaru`), bukan isi form mentah. Validasi adalah tugas lapisan `routes`;
service bisa memercayai input-nya.

**Buat `src/services/auth.rs`:**

<!-- berkas: src/services/auth.rs dari tahap-2 -->
```rust
//! Password, login, dan sesi (bagian 8.6 dokumen perancangan).
//!
//! Cookie `sesi` berisi token acak 32 byte dalam bentuk hex. Database hanya
//! menyimpan hash SHA-256 token itu, sehingga orang yang bisa membaca tabel
//! `sesi` tetap tidak bisa memakai sesi orang lain.

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use chrono::{DateTime, TimeDelta, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::{PenggunaLogin, Peran};
use crate::services::pengguna::{self, PenggunaBaru};
use crate::util::validasi;

/// Pesan yang sama untuk semua kegagalan login, supaya penyerang tidak bisa
/// menebak username mana yang terdaftar.
pub const PESAN_LOGIN_GAGAL: &str = "Username atau password salah";

/// Hash argon2 dari teks acak yang tidak pernah dipakai sebagai password.
///
/// Jika username tidak ada, password tetap diverifikasi terhadap hash ini,
/// supaya waktu respons login gagal selalu kira-kira sama.
const HASH_TIRUAN: &str = "$argon2id$v=19$m=19456,t=2,p=1$QW8FrurDQPsatlYV5dcGgw$9iSOxHlU4rQQQKmyeM7ciBLcu8Z7AjH7Mo8IZJP6OtM";

/// Membuat hash argon2 (string PHC) dari password.
///
/// Hashing argon2 sengaja berat untuk CPU. Jika dijalankan langsung di dalam
/// fungsi async, satu thread tokio akan sibuk dan request lain ikut tertahan.
/// `spawn_blocking` memindahkannya ke thread khusus pekerjaan berat.
/// `password` diterima sebagai `String` (bukan `&str`) karena closure di thread
/// lain harus *memiliki* datanya sendiri (`move`).
pub async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|e| AppError::Internal(format!("gagal membuat hash password: {e}")))
    })
    .await
    .map_err(|e| AppError::Internal(format!("tugas hash password gagal: {e}")))?
}

/// Memeriksa password terhadap hash argon2. `Ok(false)` berarti password salah.
pub async fn verifikasi_password(password: String, hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .verify_password(password.as_bytes(), hash.as_str())
            .is_ok()
    })
    .await
    .map_err(|e| AppError::Internal(format!("tugas verifikasi password gagal: {e}")))
}

/// Token acak 32 byte dalam bentuk hex (64 karakter), untuk cookie `sesi`.
pub fn buat_token() -> String {
    let mut byte = [0u8; 32];
    // `rand::fill` memakai generator acak yang aman untuk kriptografi
    // (ThreadRng, yang diisi ulang dari sumber acak sistem operasi).
    rand::fill(&mut byte[..]);
    hex::encode(byte)
}

/// Hash SHA-256 token dalam bentuk hex; inilah yang disimpan di tabel `sesi`.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Hasil login yang berhasil.
pub struct SesiBaru {
    /// Token mentah untuk cookie. Jangan pernah ditulis ke log.
    pub token: String,
    pub pengguna: PenggunaLogin,
}

#[derive(sqlx::FromRow)]
struct BarisLogin {
    id: i64,
    username: String,
    nama: String,
    #[sqlx(try_from = "String")]
    peran: Peran,
    aktif: bool,
    password_hash: String,
}

/// Memeriksa username dan password, lalu membuat sesi baru.
pub async fn login(
    db: &PgPool,
    username: &str,
    password: &str,
    sekarang: DateTime<Utc>,
    lama_sesi_jam: i64,
) -> Result<SesiBaru, AppError> {
    let username = username.trim().to_lowercase();
    let baris = sqlx::query_as::<_, BarisLogin>(
        "SELECT id, username, nama, peran, aktif, password_hash FROM pengguna WHERE username = $1",
    )
    .bind(&username)
    .fetch_optional(db)
    .await?;

    // Verifikasi tetap dijalankan walaupun username tidak ada.
    let hash = match &baris {
        Some(b) => b.password_hash.clone(),
        None => HASH_TIRUAN.to_string(),
    };
    let password_benar = verifikasi_password(password.to_string(), hash).await?;

    let baris = match baris {
        Some(b) if password_benar && b.aktif => b,
        _ => return Err(AppError::Validasi(PESAN_LOGIN_GAGAL.to_string())),
    };

    let token = buat_sesi(db, baris.id, sekarang, lama_sesi_jam).await?;
    Ok(SesiBaru {
        token,
        pengguna: PenggunaLogin {
            id: baris.id,
            username: baris.username,
            nama: baris.nama,
            peran: baris.peran,
        },
    })
}

/// Membuat baris sesi baru dan mengembalikan token mentahnya.
pub async fn buat_sesi(
    db: &PgPool,
    pengguna_id: i64,
    sekarang: DateTime<Utc>,
    lama_sesi_jam: i64,
) -> Result<String, AppError> {
    let token = buat_token();
    let kedaluwarsa = sekarang + TimeDelta::hours(lama_sesi_jam);
    sqlx::query(
        "INSERT INTO sesi (token_hash, pengguna_id, kedaluwarsa_pada, dibuat_pada)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(hash_token(&token))
    .bind(pengguna_id)
    .bind(kedaluwarsa)
    .bind(sekarang)
    .execute(db)
    .await?;
    Ok(token)
}

/// Mencari pengguna pemilik token. `None` jika token tidak dikenal, sesinya
/// kedaluwarsa, atau penggunanya nonaktif.
pub async fn pengguna_dari_token(
    db: &PgPool,
    token: &str,
    sekarang: DateTime<Utc>,
) -> Result<Option<PenggunaLogin>, AppError> {
    let pengguna = sqlx::query_as::<_, PenggunaLogin>(
        "SELECT p.id, p.username, p.nama, p.peran
         FROM sesi s
         JOIN pengguna p ON p.id = s.pengguna_id
         WHERE s.token_hash = $1 AND s.kedaluwarsa_pada > $2 AND p.aktif",
    )
    .bind(hash_token(token))
    .bind(sekarang)
    .fetch_optional(db)
    .await?;
    Ok(pengguna)
}

/// Logout: menghapus baris sesi milik token ini.
pub async fn logout(db: &PgPool, token: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sesi WHERE token_hash = $1")
        .bind(hash_token(token))
        .execute(db)
        .await?;
    Ok(())
}

/// Mengganti password sendiri. Semua sesi lain milik pengguna ini dihapus,
/// tetapi sesi yang sedang dipakai (`token_sekarang`) tetap berlaku.
pub async fn ganti_password(
    db: &PgPool,
    pengguna_id: i64,
    password_lama: &str,
    password_baru: &str,
    token_sekarang: &str,
) -> Result<(), AppError> {
    let hash_lama: String = sqlx::query_scalar("SELECT password_hash FROM pengguna WHERE id = $1")
        .bind(pengguna_id)
        .fetch_optional(db)
        .await?
        .ok_or(AppError::TidakDitemukan)?;

    if !verifikasi_password(password_lama.to_string(), hash_lama).await? {
        return Err(AppError::Validasi("Password lama salah".to_string()));
    }

    let hash_baru = hash_password(password_baru.to_string()).await?;

    let mut tx = db.begin().await?;
    sqlx::query("UPDATE pengguna SET password_hash = $1 WHERE id = $2")
        .bind(hash_baru)
        .bind(pengguna_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1 AND token_hash <> $2")
        .bind(pengguna_id)
        .bind(hash_token(token_sekarang))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Membuat akun pemilik pertama jika tabel `pengguna` masih kosong.
///
/// Mengembalikan `true` jika akun baru dibuat. Gagal jika tabel kosong tetapi
/// username atau password pemilik tidak diberikan.
pub async fn bootstrap_pemilik(
    db: &PgPool,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<bool, AppError> {
    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pengguna")
        .fetch_one(db)
        .await?;
    if jumlah > 0 {
        return Ok(false);
    }

    let (Some(username), Some(password)) = (username, password) else {
        return Err(AppError::Internal(
            "tabel pengguna masih kosong; isi PEMILIK_USERNAME dan PEMILIK_PASSWORD di .env \
             untuk membuat akun pemilik pertama"
                .to_string(),
        ));
    };
    let username = validasi::username(username)
        .map_err(|e| AppError::Internal(format!("PEMILIK_USERNAME tidak valid: {e}")))?;
    let password = validasi::password(password)
        .map_err(|e| AppError::Internal(format!("PEMILIK_PASSWORD tidak valid: {e}")))?;

    pengguna::buat(
        db,
        PenggunaBaru {
            username,
            nama: "Pemilik".to_string(),
            password,
            peran: Peran::Pemilik,
        },
    )
    .await?;
    Ok(true)
}

/// Menghapus sesi yang sudah kedaluwarsa. Mengembalikan jumlah baris terhapus.
pub async fn bersihkan_sesi_kedaluwarsa(
    db: &PgPool,
    sekarang: DateTime<Utc>,
) -> Result<u64, AppError> {
    let hasil = sqlx::query("DELETE FROM sesi WHERE kedaluwarsa_pada <= $1")
        .bind(sekarang)
        .execute(db)
        .await?;
    Ok(hasil.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_acak_64_karakter_hex() {
        let a = buat_token();
        let b = buat_token();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn hash_token_berbeda_dari_token() {
        let token = buat_token();
        let hash = hash_token(&token);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, token);
        assert_eq!(hash, hash_token(&token));
    }

    #[tokio::test]
    async fn hash_dan_verifikasi_password() {
        let hash = hash_password("rahasia-sekali".to_string()).await.unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(
            verifikasi_password("rahasia-sekali".to_string(), hash.clone())
                .await
                .unwrap()
        );
        assert!(
            !verifikasi_password("salah".to_string(), hash)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn hash_tiruan_adalah_hash_yang_sah() {
        // Jika HASH_TIRUAN rusak, verifikasi akan gagal parse (bukan sekadar
        // "password salah") dan waktunya tidak lagi menyerupai login sungguhan.
        assert!(
            !verifikasi_password("apa saja".to_string(), HASH_TIRUAN.to_string())
                .await
                .unwrap()
        );
        assert!(argon2::password_hash::phc::PasswordHash::new(HASH_TIRUAN).is_ok());
    }
}
```
<!-- /berkas -->

File ini inti keamanan aplikasi. Bagian-bagian pentingnya:

**Password dengan argon2 di `spawn_blocking`.** argon2 **sengaja** lambat supaya
penyerang yang mencuri database butuh waktu sangat lama untuk menebak password.
Kalau dijalankan langsung di fungsi async, thread tokio ikut tertahan dan request
lain menunggu. `spawn_blocking` memindahkan pekerjaan ke thread khusus (bab
[A11](A11-async-dan-konkurensi.md)).

- Closure `move || { ... }` dijalankan di thread lain yang bisa hidup lebih lama
  dari pemanggilnya. Karena itu closure harus **memiliki** datanya: parameter
  `hash_password` bertipe `String`, bukan `&str`. Coba ganti dengan `&str`;
  compiler akan menolak dengan pesan `borrowed data escapes outside of function`.
- Ada dua `map_err`: satu untuk error hashing, satu lagi untuk error tugas
  (misalnya thread panik). `.await` pada `spawn_blocking` menghasilkan
  `Result<Result<String, AppError>, JoinError>`. `?` di akhir membuka lapisan
  luarnya.

**Token sesi: acak di cookie, hash di database.** `buat_token` membuat 32 byte
acak lalu menulisnya sebagai hex. `hash_token` menghitung SHA-256-nya. Cookie
browser berisi token, sedangkan database hanya menyimpan hash. Jika tabel `sesi`
bocor, isinya tidak bisa dipakai sebagai cookie karena hash tidak bisa dibalik.

**Login yang tidak membocorkan username.** Di fungsi `login`, verifikasi password
tetap dijalankan walaupun username tidak ada, memakai `HASH_TIRUAN`. Tanpa itu,
login dengan username yang tidak ada selesai jauh lebih cepat, dan penyerang bisa
menebak username mana yang terdaftar dari waktu respons. Perhatikan juga *match
guard* `Some(b) if password_benar && b.aktif => b`: satu cabang `_` menangani
"password salah", "akun nonaktif", dan "username tidak ada" sekaligus, dengan
pesan yang sama.

**Waktu sebagai parameter.** `buat_sesi`, `pengguna_dari_token`, dan
`bersihkan_sesi_kedaluwarsa` menerima `sekarang: DateTime<Utc>`, bukan memanggil
`Utc::now()` sendiri. Tes bisa memberi waktu tertentu, misalnya untuk menguji
sesi yang sudah kedaluwarsa, tanpa menunggu 12 jam.

**`bootstrap_pemilik`** membuat akun pemilik pertama dari `.env`, hanya jika tabel
`pengguna` masih kosong.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `18 passed`.

## Langkah 5 — Extractor `PenggunaLogin` dan `Pemilik`

**Ganti isi `Cargo.toml`** dengan versi lengkap Tahap 2, yang menambahkan
`axum-extra` dengan fitur `cookie`:

<!-- berkas: Cargo.toml dari tahap-2 -->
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

Salin lagi `Cargo.lock` dari tag `tahap-2`.

<!-- salin: Cargo.lock dari tahap-2 -->

**Buat `src/auth/mod.rs`:**

<!-- berkas: src/auth/mod.rs dari tahap-2 -->
```rust
//! Autentikasi di sisi HTTP: extractor `PenggunaLogin` dan `Pemilik`, serta
//! middleware cek header `Origin`.
//!
//! Logika password dan sesi ada di `services/auth.rs`; modul ini hanya
//! menghubungkannya dengan request axum.

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::Utc;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;

/// Nama cookie sesi.
pub const NAMA_COOKIE_SESI: &str = "sesi";

/// Membuat cookie sesi dengan flag keamanan yang benar.
///
/// - `HttpOnly`: JavaScript tidak bisa membaca cookie, jadi XSS tidak bisa mencurinya.
/// - `SameSite=Lax`: cookie tidak ikut terkirim pada POST dari situs lain.
/// - `Secure`: hanya dikirim lewat HTTPS (diaktifkan di produksi).
///
/// Cookie tidak diberi `Max-Age`, jadi hilang saat browser ditutup. Masa
/// berlaku sesi yang sebenarnya dijaga di database (`kedaluwarsa_pada`).
pub fn cookie_sesi(token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((NAMA_COOKIE_SESI, token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .path("/")
        .secure(secure)
        .build()
}

/// Cookie kosong untuk menghapus cookie sesi di browser.
pub fn cookie_hapus_sesi() -> Cookie<'static> {
    Cookie::build((NAMA_COOKIE_SESI, "")).path("/").build()
}

/// Token sesi mentah dari cookie request, jika ada.
pub fn token_dari_cookie(jar: &CookieJar) -> Option<String> {
    jar.get(NAMA_COOKIE_SESI).map(|c| c.value().to_string())
}

/// Extractor: handler yang menerima `PenggunaLogin` hanya berjalan jika
/// request membawa cookie sesi yang sah. Jika tidak, hasilnya
/// `AppError::BelumLogin`, yang diarahkan ke halaman login.
///
/// Sejak axum 0.8, trait ini cukup diimplementasikan dengan `async fn` biasa
/// tanpa makro `#[async_trait]`.
impl FromRequestParts<AppState> for PenggunaLogin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Jika extractor ini sudah berjalan untuk request yang sama
        // (misalnya lewat `Pemilik`), pakai hasilnya agar tidak query dua kali.
        if let Some(pengguna) = parts.extensions.get::<PenggunaLogin>() {
            return Ok(pengguna.clone());
        }

        let jar = CookieJar::from_headers(&parts.headers);
        let token = token_dari_cookie(&jar).ok_or(AppError::BelumLogin)?;
        let pengguna = services::auth::pengguna_dari_token(&state.db, &token, Utc::now())
            .await?
            .ok_or(AppError::BelumLogin)?;

        parts.extensions.insert(pengguna.clone());
        Ok(pengguna)
    }
}

/// Extractor untuk rute khusus pemilik. Kasir mendapat 403 (`Terlarang`).
///
/// Ini *newtype*: struct dengan satu field yang membungkus `PenggunaLogin`,
/// sehingga tipe handler langsung menunjukkan siapa yang boleh memanggilnya.
pub struct Pemilik(pub PenggunaLogin);

impl FromRequestParts<AppState> for Pemilik {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let pengguna = PenggunaLogin::from_request_parts(parts, state).await?;
        if pengguna.adalah_pemilik() {
            Ok(Pemilik(pengguna))
        } else {
            Err(AppError::Terlarang)
        }
    }
}

/// Middleware: tolak request yang mengubah data (selain GET/HEAD) jika
/// membawa header `Origin` yang berbeda dari `BASE_URL`.
///
/// Ini lapisan pertahanan tambahan terhadap CSRF, di samping `SameSite=Lax`.
pub async fn cek_origin(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let metode_aman = matches!(*request.method(), Method::GET | Method::HEAD);
    if !metode_aman
        && let Some(origin) = request.headers().get(header::ORIGIN)
        && origin.as_bytes() != state.config.base_url.as_bytes()
    {
        tracing::warn!(origin = ?origin, "request ditolak: Origin tidak cocok");
        return AppError::Terlarang.into_response();
    }
    next.run(request).await
}
```
<!-- /berkas -->

**Extractor** adalah tipe yang bisa dibuat axum dari request, seperti `State` di
Tahap 1. Dengan mengimplementasikan trait `FromRequestParts` untuk
`PenggunaLogin`, kita mengajari axum cara membuatnya: baca cookie, cari sesinya
di database, dan tolak dengan `AppError::BelumLogin` jika tidak ada.

Hasilnya, handler cukup menulis satu parameter untuk menolak tamu:

```rust
// src/routes/kasir.rs
pub async fn layar(pengguna: PenggunaLogin) -> Result<impl IntoResponse, AppError> {
```

- Hasil pencarian disimpan di `parts.extensions`. Jika satu request memakai
  extractor ini dua kali (misalnya lewat `Pemilik`), database hanya ditanya
  sekali.
- `Pemilik` adalah *newtype* yang memanggil extractor `PenggunaLogin`, lalu
  memeriksa perannya. Handler `daftar(Pemilik(pemilik): Pemilik, ...)` memakai
  *pattern* di parameter untuk langsung membuka bungkusnya.
- Sejak axum 0.8, `async fn` bisa ditulis langsung di dalam `impl` trait, tanpa
  makro `#[async_trait]`.
- `cookie_sesi` membuat cookie `HttpOnly` (tidak bisa dibaca JavaScript),
  `SameSite=Lax`, `Path=/`, dan `Secure` jika `COOKIE_SECURE=true`.
- Middleware `cek_origin` menolak POST yang header `Origin`-nya bukan `BASE_URL`,
  sebagai lapisan tambahan melawan CSRF (situs lain yang diam-diam mengirim form
  ke aplikasi kita).

**Ganti isi `src/lib.rs`:** tambahkan `pub mod auth;`.

<!-- beda: src/lib.rs tahap-1..tahap-2 -->
```diff
@@ -5,6 +5,7 @@
 
 use axum::Router;
 
+pub mod auth;
 pub mod config;
 pub mod error;
 pub mod models;
```
<!-- /beda -->

<!-- berkas: src/lib.rs dari tahap-2 -->
```rust
//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

use axum::Router;

pub mod auth;
pub mod config;
pub mod error;
pub mod models;
pub mod routes;
pub mod services;
pub mod state;
pub mod util;
pub mod views;

pub use state::AppState;

/// Membuat aplikasi axum lengkap dari state yang sudah siap.
///
/// Fungsi ini dipakai `main.rs` saat server berjalan dan juga oleh tes HTTP,
/// sehingga tes menguji router yang sama persis dengan aplikasi sungguhan.
pub fn buat_app(state: AppState) -> Router {
    routes::router(state)
}
```
<!-- /berkas -->

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

## Langkah 6 — Layout yang tahu siapa yang login

Menu di atas halaman kini bergantung pada pengguna: pemilik melihat menu
Pengguna, kasir tidak. Karena itu `Layout` menyimpan pengguna yang sedang login.

**Ganti isi `src/views.rs`.** Perubahannya:

<!-- beda: src/views.rs tahap-1..tahap-2 -->
```diff
@@ -5,6 +5,7 @@ use axum::http::HeaderMap;
 use axum::response::Html;
 
 use crate::error::AppError;
+use crate::models::pengguna::PenggunaLogin;
 
 /// Merender template menjadi HTML yang siap dikirim axum.
 ///
@@ -64,27 +65,35 @@ pub fn pesan_dari_kode(kode: &str) -> Option<Pesan> {
     }
 }
 
-/// Data yang dibutuhkan `base.html` di setiap halaman.
+/// Data yang dibutuhkan `base.html` dan `nav.html` di setiap halaman.
 pub struct Layout {
     pub judul: String,
+    /// Pengguna yang sedang login; `None` di halaman login dan halaman error.
+    pub pengguna: Option<PenggunaLogin>,
     /// Nama menu yang sedang aktif, misalnya `produk`, untuk menandai navigasi.
     pub menu: &'static str,
     pub pesan: Option<Pesan>,
 }
 
 impl Layout {
-    /// Layout untuk halaman biasa.
-    pub fn baru(judul: impl Into<String>, menu: &'static str) -> Layout {
+    /// Layout untuk halaman milik pengguna yang sudah login.
+    pub fn baru(judul: impl Into<String>, menu: &'static str, pengguna: &PenggunaLogin) -> Layout {
         Layout {
             judul: judul.into(),
+            pengguna: Some(pengguna.clone()),
             menu,
             pesan: None,
         }
     }
 
-    /// Layout untuk halaman tanpa menu aktif, misalnya halaman error.
+    /// Layout tanpa pengguna, misalnya untuk halaman login dan halaman error.
     pub fn tamu(judul: impl Into<String>) -> Layout {
-        Layout::baru(judul, "")
+        Layout {
+            judul: judul.into(),
+            pengguna: None,
+            menu: "",
+            pesan: None,
+        }
     }
 
     /// Menambahkan pesan dari kode `?pesan=`, jika kodenya dikenal.
@@ -92,6 +101,21 @@ impl Layout {
         self.pesan = kode.and_then(pesan_dari_kode);
         self
     }
+
+    /// Menambahkan pesan gagal dengan teks tetap.
+    pub fn dengan_pesan_gagal(mut self, teks: &'static str) -> Layout {
+        self.pesan = Some(Pesan {
+            jenis: "gagal",
+            teks,
+        });
+        self
+    }
+}
+
+/// Parameter `?pesan=<kode>` yang dibaca halaman setelah redirect.
+#[derive(Debug, Default, serde::Deserialize)]
+pub struct ParamPesan {
+    pub pesan: Option<String>,
 }
 
 /// Filter kustom Askama.
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/views.rs</code> setelah diubah</summary>

<!-- berkas: src/views.rs dari tahap-2 -->
```rust
//! Bantuan merender template Askama, data layout bersama, dan filter kustom.

use askama::Template;
use axum::http::HeaderMap;
use axum::response::Html;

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

/// Pesan singkat yang tampil di atas halaman.
#[derive(Debug, Clone)]
pub struct Pesan {
    /// `sukses` atau `gagal`, dipakai sebagai nama kelas CSS.
    pub jenis: &'static str,
    pub teks: &'static str,
}

/// Memetakan kode `?pesan=<kode>` ke teks tetap.
///
/// Teks tidak pernah diambil langsung dari URL, supaya orang lain tidak bisa
/// membuat tautan yang menampilkan pesan palsu di aplikasi kita.
pub fn pesan_dari_kode(kode: &str) -> Option<Pesan> {
    let sukses = |teks| {
        Some(Pesan {
            jenis: "sukses",
            teks,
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

    /// Menambahkan pesan gagal dengan teks tetap.
    pub fn dengan_pesan_gagal(mut self, teks: &'static str) -> Layout {
        self.pesan = Some(Pesan {
            jenis: "gagal",
            teks,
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
```
<!-- /berkas -->

</details>

- `Layout::baru` kini meminta `&PenggunaLogin`. Compiler akan menunjuk setiap
  pemanggil lama yang belum diperbarui; inilah cara Rust membantu perubahan
  besar.
- `Layout::tamu` untuk halaman tanpa pengguna: login dan error.
- `ParamPesan` membaca `?pesan=...` dari URL. `#[derive(serde::Deserialize)]`
  membuat axum bisa mengisinya otomatis lewat extractor `Query`.

**Ganti isi `templates/komponen/nav.html`:**

<!-- beda: templates/komponen/nav.html tahap-1..tahap-2 -->
```diff
@@ -1,7 +1,26 @@
-<header class="container">
+<header class="container tidak-dicetak">
   <nav>
     <ul>
       <li><a href="/" class="merek"><strong>Kasir UMKM</strong></a></li>
     </ul>
+    {% if let Some(p) = layout.pengguna %}
+    <ul>
+      {% if p.adalah_pemilik() %}
+      <li><a href="/dasbor" {% if layout.menu == "dasbor" %}aria-current="page"{% endif %}>Dasbor</a></li>
+      {% endif %}
+      <li><a href="/kasir" {% if layout.menu == "kasir" %}aria-current="page"{% endif %}>Kasir</a></li>
+      {% if p.adalah_pemilik() %}
+      <li><a href="/pengguna" {% if layout.menu == "pengguna" %}aria-current="page"{% endif %}>Pengguna</a></li>
+      {% endif %}
+    </ul>
+    <ul>
+      <li><a href="/akun/password" {% if layout.menu == "akun" %}aria-current="page"{% endif %} title="Ganti password">{{ p.nama }} ({{ p.peran }})</a></li>
+      <li>
+        <form method="post" action="/logout">
+          <button type="submit" class="secondary outline">Keluar</button>
+        </form>
+      </li>
+    </ul>
+    {% endif %}
   </nav>
 </header>
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>templates/komponen/nav.html</code> setelah diubah</summary>

<!-- berkas: templates/komponen/nav.html dari tahap-2 -->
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

Tombol Keluar adalah form POST, bukan tautan biasa. Tautan memakai GET, dan
permintaan GET seharusnya tidak mengubah apa pun. Jika logout bisa lewat GET,
situs lain bisa membuat pengguna kita keluar hanya dengan memasang gambar
berisi URL itu.

**Ganti isi `src/routes/beranda.rs`.** Beranda tidak lagi menampilkan halaman,
melainkan mengarahkan pengguna sesuai perannya:

<!-- beda: src/routes/beranda.rs tahap-1..tahap-2 -->
```diff
@@ -1,30 +1,21 @@
 //! Beranda dan pemeriksaan kesehatan aplikasi.
 
-use askama::Template;
 use axum::extract::State;
 use axum::http::StatusCode;
-use axum::response::{IntoResponse, Response};
+use axum::response::{IntoResponse, Redirect, Response};
 
-use crate::error::AppError;
+use crate::models::pengguna::PenggunaLogin;
 use crate::services;
 use crate::state::AppState;
-use crate::views::{Layout, render};
 
-/// Beranda sementara: menampilkan nama toko dari database.
-#[derive(Template)]
-#[template(path = "beranda/index.html")]
-struct HalamanBeranda {
-    layout: Layout,
-    nama_toko: String,
-}
-
-/// `GET /`
-pub async fn index(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
-    let pengaturan = services::pengaturan::ambil(&state.db).await?;
-    render(&HalamanBeranda {
-        layout: Layout::baru("Beranda", "beranda"),
-        nama_toko: pengaturan.nama_toko,
-    })
+/// `GET /`: pemilik diarahkan ke dasbor, kasir ke layar kasir.
+/// Tamu otomatis diarahkan ke `/login` oleh extractor `PenggunaLogin`.
+pub async fn index(pengguna: PenggunaLogin) -> Redirect {
+    if pengguna.adalah_pemilik() {
+        Redirect::to("/dasbor")
+    } else {
+        Redirect::to("/kasir")
+    }
 }
 
 /// `GET /health`: `OK` jika database bisa dihubungi, 503 jika tidak.
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/beranda.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/beranda.rs dari tahap-2 -->
```rust
//! Beranda dan pemeriksaan kesehatan aplikasi.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};

use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;

/// `GET /`: pemilik diarahkan ke dasbor, kasir ke layar kasir.
/// Tamu otomatis diarahkan ke `/login` oleh extractor `PenggunaLogin`.
pub async fn index(pengguna: PenggunaLogin) -> Redirect {
    if pengguna.adalah_pemilik() {
        Redirect::to("/dasbor")
    } else {
        Redirect::to("/kasir")
    }
}

/// `GET /health`: `OK` jika database bisa dihubungi, 503 jika tidak.
pub async fn health(State(state): State<AppState>) -> Response {
    match services::cek_database(&state.db).await {
        Ok(()) => (StatusCode::OK, "OK").into_response(),
        Err(error) => {
            tracing::warn!(%error, "health check gagal");
            (StatusCode::SERVICE_UNAVAILABLE, "DATABASE TIDAK TERSEDIA").into_response()
        }
    }
}
```
<!-- /berkas -->

</details>

Tamu yang membuka `/` otomatis diarahkan ke `/login`: extractor `PenggunaLogin`
menolak dengan `AppError::BelumLogin`, dan middleware dari Tahap 1 mengubahnya
menjadi redirect.

**Hapus `templates/beranda/index.html`**, karena tidak dipakai lagi:

```bash
rm templates/beranda/index.html
```

<!-- hapus: templates/beranda/index.html -->

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

Tes `tests/beranda_tahap1.rs` sekarang akan gagal karena beranda tidak lagi
menampilkan nama toko. Kita menghapusnya di Langkah 10; sampai saat itu, cukup
pakai `cargo check`.

## Langkah 7 — Halaman login, logout, dan ganti password

Rute-rute di langkah ini dan langkah berikutnya baru didaftarkan di
`src/routes/mod.rs` pada akhir Langkah 8. Sampai saat itu Cargo belum
mengompilasinya, jadi pemeriksaannya dilakukan di akhir Langkah 8.

**Buat `templates/komponen/macros.html`**, macro Askama untuk satu field form:

<!-- berkas: templates/komponen/macros.html dari tahap-2 -->
```html
{#- Macro form bersama. Dipakai dengan:
    {% import "komponen/macros.html" as m %}
    {% call m::field("Nama", "nama", form.nama, error.untuk("nama")) %}{% endcall %} -#}

{% macro field(label, nama, nilai, error, jenis = "text") %}
<label for="{{ nama }}">{{ label }}</label>
{% if let Some(pesan) = error %}
<input type="{{ jenis }}" id="{{ nama }}" name="{{ nama }}" value="{{ nilai }}" aria-invalid="true" aria-describedby="{{ nama }}-error">
<small class="error-field" id="{{ nama }}-error">{{ pesan }}</small>
{% else %}
<input type="{{ jenis }}" id="{{ nama }}" name="{{ nama }}" value="{{ nilai }}">
{% endif %}
{% endmacro %}
```
<!-- /berkas -->

Macro adalah potongan template yang bisa dipanggil berulang dengan parameter
berbeda. Field yang punya error diberi `aria-invalid` dan pesan di bawahnya.
Askama 0.16 mewajibkan `{% endcall %}` setelah setiap `{% call %}`.

**Buat `templates/auth/login.html`:**

<!-- berkas: templates/auth/login.html dari tahap-2 -->
```html
{% extends "base.html" %}
{% block konten %}
<article class="kartu-login">
  <header><h1>Masuk</h1></header>
  {% if let Some(pesan) = error %}
  <p class="pesan pesan-gagal" role="alert">{{ pesan }}</p>
  {% endif %}
  <form method="post" action="/login">
    <label for="username">Username</label>
    <input type="text" id="username" name="username" value="{{ username }}" autocomplete="username" autocapitalize="none" required autofocus>
    <label for="password">Password</label>
    <input type="password" id="password" name="password" autocomplete="current-password" required>
    <button type="submit">Masuk</button>
  </form>
</article>
{% endblock %}
```
<!-- /berkas -->

**Buat `src/routes/auth.rs`:**

<!-- berkas: src/routes/auth.rs dari tahap-2 -->
```rust
//! Halaman login, proses login, dan logout.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use chrono::Utc;
use serde::Deserialize;

use crate::auth::{cookie_hapus_sesi, cookie_sesi, token_dari_cookie};
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;
use crate::views::{Layout, ParamPesan, render};

#[derive(Template)]
#[template(path = "auth/login.html")]
struct HalamanLogin {
    layout: Layout,
    username: String,
    error: Option<String>,
}

/// `GET /login`
pub async fn halaman_login(Query(param): Query<ParamPesan>) -> Result<impl IntoResponse, AppError> {
    render(&HalamanLogin {
        layout: Layout::tamu("Masuk").dengan_pesan(param.pesan.as_deref()),
        username: String::new(),
        error: None,
    })
}

#[derive(Deserialize)]
pub struct LoginForm {
    username: String,
    password: String,
}

/// `POST /login`
pub async fn proses_login(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let hasil = services::auth::login(
        &state.db,
        &form.username,
        &form.password,
        Utc::now(),
        state.config.lama_sesi_jam,
    )
    .await;

    match hasil {
        Ok(sesi) => {
            tracing::info!(username = %sesi.pengguna.username, "login berhasil");
            let jar = jar.add(cookie_sesi(sesi.token, state.config.cookie_secure));
            Ok((jar, Redirect::to("/")).into_response())
        }
        Err(AppError::Validasi(pesan)) => {
            // Password tidak pernah ditulis ke log; username boleh.
            tracing::warn!(username = %form.username.trim(), "login gagal");
            let html = render(&HalamanLogin {
                layout: Layout::tamu("Masuk"),
                username: form.username,
                error: Some(pesan),
            })?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
        }
        Err(error) => Err(error),
    }
}

/// `POST /logout`: hapus sesi di database dan cookie di browser.
pub async fn logout(
    State(state): State<AppState>,
    _pengguna: PenggunaLogin,
    jar: CookieJar,
) -> Result<impl IntoResponse, AppError> {
    if let Some(token) = token_dari_cookie(&jar) {
        services::auth::logout(&state.db, &token).await?;
    }
    Ok((
        jar.remove(cookie_hapus_sesi()),
        Redirect::to("/login?pesan=keluar"),
    ))
}
```
<!-- /berkas -->

- `LoginForm` dengan `#[derive(Deserialize)]` diisi axum dari body form lewat
  extractor `Form`. `Form` membaca body request, jadi harus menjadi parameter
  **terakhir**.
- Jika login berhasil, `proses_login` memasang cookie lewat `CookieJar` lalu
  mengarahkan ke beranda. Jika gagal, halaman login dirender ulang dengan pesan
  umum dan username yang tadi diketik, tanpa password.

**Buat `templates/akun/password.html`:**

<!-- berkas: templates/akun/password.html dari tahap-2 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<h1>Ganti password</h1>
<form method="post" action="/akun/password" class="form-sempit">
  {% call m::field("Password lama", "password_lama", "", error.untuk("password_lama"), "password") %}{% endcall %}
  {% call m::field("Password baru (minimal 8 karakter)", "password_baru", "", error.untuk("password_baru"), "password") %}{% endcall %}
  {% call m::field("Ulangi password baru", "ulangi_password", "", error.untuk("ulangi_password"), "password") %}{% endcall %}
  <button type="submit">Simpan password</button>
</form>
<p><small>Setelah password diganti, sesi login Anda di perangkat lain otomatis keluar.</small></p>
{% endblock %}
```
<!-- /berkas -->

**Buat `src/routes/akun.rs`:**

<!-- berkas: src/routes/akun.rs dari tahap-2 -->
```rust
//! Ganti password sendiri.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use crate::auth::token_dari_cookie;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, render};

#[derive(Template)]
#[template(path = "akun/password.html")]
struct HalamanPassword {
    layout: Layout,
    error: ErrorForm,
}

/// `GET /akun/password`
pub async fn halaman_password(
    pengguna: PenggunaLogin,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    render(&HalamanPassword {
        layout: Layout::baru("Ganti password", "akun", &pengguna)
            .dengan_pesan(param.pesan.as_deref()),
        error: ErrorForm::default(),
    })
}

#[derive(Deserialize)]
pub struct PasswordForm {
    password_lama: String,
    password_baru: String,
    ulangi_password: String,
}

impl PasswordForm {
    /// Memeriksa isian form; hasilnya password baru yang sah.
    fn validasi(&self) -> Result<String, Vec<ErrorField>> {
        let mut error = Vec::new();
        if self.password_lama.is_empty() {
            error.push(ErrorField::baru("password_lama", "Wajib diisi"));
        }
        let baru = validasi::password(&self.password_baru)
            .map_err(|pesan| error.push(ErrorField::baru("password_baru", pesan)))
            .ok();
        if self.ulangi_password != self.password_baru {
            error.push(ErrorField::baru(
                "ulangi_password",
                "Tidak sama dengan password baru",
            ));
        }
        match baru {
            Some(baru) if error.is_empty() => Ok(baru),
            _ => Err(error),
        }
    }
}

/// `POST /akun/password`
pub async fn ganti_password(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    jar: CookieJar,
    Form(form): Form<PasswordForm>,
) -> Result<Response, AppError> {
    let tampilkan_error = |error: Vec<ErrorField>| -> Result<Response, AppError> {
        let html = render(&HalamanPassword {
            layout: Layout::baru("Ganti password", "akun", &pengguna),
            error: ErrorForm(error),
        })?;
        Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
    };

    let password_baru = match form.validasi() {
        Ok(baru) => baru,
        Err(error) => return tampilkan_error(error),
    };
    let token = token_dari_cookie(&jar).ok_or(AppError::BelumLogin)?;

    match services::auth::ganti_password(
        &state.db,
        pengguna.id,
        &form.password_lama,
        &password_baru,
        &token,
    )
    .await
    {
        Ok(()) => Ok(Redirect::to("/akun/password?pesan=password-diganti").into_response()),
        Err(AppError::Validasi(pesan)) => {
            tampilkan_error(vec![ErrorField::baru("password_lama", pesan)])
        }
        Err(error) => Err(error),
    }
}
```
<!-- /berkas -->

`PasswordForm::validasi` adalah contoh pertama pola validasi form. Setiap field
diperiksa, dan errornya dikumpulkan di `Vec<ErrorField>`:

```rust
// src/routes/pengguna.rs
let username = validasi::username(&self.username)
    .map_err(|p| error.push(ErrorField::baru("username", p)))
    .ok();
```

`.map_err(...).ok()` mencatat error lalu mengubah hasilnya menjadi `Option`.
Semua field tetap diperiksa, sehingga pengguna melihat semua kesalahan sekaligus,
bukan satu per satu.

## Langkah 8 — Dasbor, layar kasir sementara, kelola pengguna, dan router

**Buat `templates/dasbor/index.html`** dan **`src/routes/dasbor.rs`.** Dasbor ini
sementara dan diganti dasbor lengkap di Tahap 6.

<!-- berkas: templates/dasbor/index.html dari tahap-2 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Dasbor</h1>
  <p>Selamat datang di {{ nama_toko }}. Ringkasan penjualan akan tampil di sini.</p>
</hgroup>
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: src/routes/dasbor.rs dari tahap-2 -->
```rust
//! Dasbor pemilik (sementara; diganti dasbor lengkap di Tahap 6).

use askama::Template;
use axum::extract::State;
use axum::response::IntoResponse;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::services;
use crate::state::AppState;
use crate::views::{Layout, render};

#[derive(Template)]
#[template(path = "dasbor/index.html")]
struct HalamanDasbor {
    layout: Layout,
    nama_toko: String,
}

/// `GET /dasbor`
pub async fn index(
    State(state): State<AppState>,
    Pemilik(pengguna): Pemilik,
) -> Result<impl IntoResponse, AppError> {
    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanDasbor {
        layout: Layout::baru("Dasbor", "dasbor", &pengguna),
        nama_toko: pengaturan.nama_toko,
    })
}
```
<!-- /berkas -->

`index(Pemilik(pemilik): Pemilik, ...)`: hanya pemilik yang bisa membuka dasbor.
Kasir mendapat halaman 403.

**Buat `templates/kasir/layar.html`** dan **`src/routes/kasir.rs`.** Layar kasir
ini juga sementara; dibangun lengkap di Tahap 5.

<!-- berkas: templates/kasir/layar.html dari tahap-2 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Kasir</h1>
  <p>Layar kasir sedang disiapkan.</p>
</hgroup>
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: src/routes/kasir.rs dari tahap-2 -->
```rust
//! Layar kasir (sementara; dibangun lengkap di Tahap 5).

use askama::Template;
use axum::response::IntoResponse;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::views::{Layout, render};

#[derive(Template)]
#[template(path = "kasir/layar.html")]
struct HalamanKasir {
    layout: Layout,
}

/// `GET /kasir`
pub async fn layar(pengguna: PenggunaLogin) -> Result<impl IntoResponse, AppError> {
    render(&HalamanKasir {
        layout: Layout::baru("Kasir", "kasir", &pengguna),
    })
}
```
<!-- /berkas -->

**Buat tiga template kelola pengguna.** `_baris.html` adalah satu baris tabel.
Nama yang diawali garis bawah menandai *partial*: potongan halaman yang juga
dikirim sendiri sebagai jawaban request htmx.

<!-- berkas: templates/pengguna/_baris.html dari tahap-2 -->
```html
<tr id="pengguna-{{ p.id }}">
  <td>{{ p.username }}</td>
  <td>{{ p.nama }}</td>
  <td>{{ p.peran }}</td>
  <td>
    {% if p.aktif %}<span class="badge badge-aktif">Aktif</span>{% else %}<span class="badge badge-nonaktif">Nonaktif</span>{% endif %}
  </td>
  <td>
    {% if p.id != pengguna_login_id %}
    <form method="post" action="/pengguna/{{ p.id }}/aktif"
          hx-post="/pengguna/{{ p.id }}/aktif" hx-target="closest tr" hx-swap="outerHTML"
          {% if p.aktif %}hx-confirm="Nonaktifkan akun {{ p.username }}? Sesi login-nya akan langsung diputus."{% endif %}>
      {% if p.aktif %}
      <input type="hidden" name="aktif" value="false">
      <button type="submit" class="secondary outline">Nonaktifkan</button>
      {% else %}
      <input type="hidden" name="aktif" value="true">
      <button type="submit" class="outline">Aktifkan</button>
      {% endif %}
    </form>
    <details>
      <summary>Reset password</summary>
      <form method="post" action="/pengguna/{{ p.id }}/reset-password">
        <fieldset role="group">
          <input type="password" name="password_baru" placeholder="Password baru" minlength="8" maxlength="128" required aria-label="Password baru untuk {{ p.username }}">
          <button type="submit">Simpan</button>
        </fieldset>
      </form>
    </details>
    {% else %}
    <small>Akun Anda</small>
    {% endif %}
  </td>
</tr>
```
<!-- /berkas -->

<!-- berkas: templates/pengguna/daftar.html dari tahap-2 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>Pengguna</h1>
  <p>Akun pemilik dan kasir yang bisa masuk ke aplikasi.</p>
</hgroup>
<p><a href="/pengguna/baru" role="button">Tambah pengguna</a></p>
<div class="overflow-auto">
<table class="rapat">
  <thead>
    <tr><th>Username</th><th>Nama</th><th>Peran</th><th>Status</th><th>Aksi</th></tr>
  </thead>
  <tbody>
    {% for p in pengguna %}
    {% include "pengguna/_baris.html" %}
    {% endfor %}
  </tbody>
</table>
</div>
{% endblock %}
```
<!-- /berkas -->

<!-- berkas: templates/pengguna/form.html dari tahap-2 -->
```html
{% extends "base.html" %}
{% import "komponen/macros.html" as m %}
{% block konten %}
<h1>Tambah pengguna</h1>
<form method="post" action="/pengguna" class="form-sempit">
  {% call m::field("Username (huruf kecil, angka, titik, garis bawah)", "username", form.username, error.untuk("username")) %}{% endcall %}
  {% call m::field("Nama", "nama", form.nama, error.untuk("nama")) %}{% endcall %}
  {% call m::field("Password (minimal 8 karakter)", "password", "", error.untuk("password"), "password") %}{% endcall %}
  <label for="peran">Peran</label>
  <select id="peran" name="peran" {% if error.untuk("peran").is_some() %}aria-invalid="true"{% endif %}>
    <option value="kasir" {% if form.peran == "kasir" %}selected{% endif %}>Kasir</option>
    <option value="pemilik" {% if form.peran == "pemilik" %}selected{% endif %}>Pemilik</option>
  </select>
  {% if let Some(pesan) = error.untuk("peran") %}<small class="error-field">{{ pesan }}</small>{% endif %}
  <div class="grid">
    <a href="/pengguna" role="button" class="secondary outline">Batal</a>
    <button type="submit">Simpan</button>
  </div>
</form>
{% endblock %}
```
<!-- /berkas -->

Tombol Nonaktifkan di `_baris.html` adalah form kecil yang bekerja dengan atau
tanpa JavaScript:

- Tanpa htmx, form dikirim biasa (`method="post" action="..."`) dan halaman
  dimuat ulang.
- Dengan htmx, `hx-post` mengirim form yang sama di latar belakang, lalu
  `hx-target="closest tr"` dan `hx-swap="outerHTML"` mengganti baris tabel itu
  saja dengan jawaban server.
- `hx-confirm` meminta konfirmasi sebelum menonaktifkan.

**Buat `src/routes/pengguna.rs`:**

<!-- berkas: src/routes/pengguna.rs dari tahap-2 -->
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

#[derive(Deserialize)]
pub struct AktifForm {
    /// `true` untuk mengaktifkan, `false` untuk menonaktifkan.
    aktif: String,
}

/// `POST /pengguna/{id}/aktif`: htmx menerima baris baru, form biasa diarahkan ulang.
pub async fn atur_aktif(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<AktifForm>,
) -> Result<Response, AppError> {
    let aktif = form.aktif == "true";
    let pengguna = services::pengguna::atur_aktif(&state.db, pemilik.id, id, aktif).await?;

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

- Handler `atur_aktif` memeriksa `adalah_htmx(&headers)`: request htmx dibalas
  `_baris.html` saja, form biasa dibalas redirect 303 ke daftar. `_baris.html`
  juga di-include oleh `daftar.html` di dalam `{% for p in pengguna %}`, jadi
  tampilannya selalu sama.
- Di akhir `PenggunaForm::validasi`, `match (username, nama, password, peran)`
  hanya berhasil jika keempatnya `Some`. Jika satu saja `None`, daftar error
  dikembalikan.
- Handler meneruskan `pemilik.id` ke `services::pengguna::atur_aktif`. Service
  itulah yang menolak pemilik menonaktifkan akunnya sendiri, dan menolak
  menonaktifkan pemilik aktif terakhir. Aturan bisnis tinggal di service, bukan
  di handler, supaya berlaku dari mana pun service dipanggil.

**Ganti isi `static/app.css`:**

<!-- beda: static/app.css tahap-1..tahap-2 -->
```diff
@@ -74,3 +74,7 @@ td button, td [role="button"] { margin: 0; padding: 0.2rem 0.6rem; font-size: 0.
 @media print {
   body > header, nav, .tidak-dicetak, #notifikasi { display: none !important; }
 }
+
+/* Form satu kolom yang tidak terlalu lebar. */
+.form-sempit, .kartu-login { max-width: 32rem; }
+.kartu-login { margin: 2rem auto; }
```
<!-- /beda -->

<!-- berkas: static/app.css dari tahap-2 -->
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
```
<!-- /berkas -->

**Ganti isi `src/routes/mod.rs`.** Daftarkan semua modul dan rute baru, serta
middleware `cek_origin`:

<!-- beda: src/routes/mod.rs tahap-1..tahap-2 -->
```diff
@@ -5,15 +5,20 @@
 
 use axum::Router;
 use axum::middleware;
-use axum::routing::get;
+use axum::routing::{get, post};
 use tower_http::services::ServeDir;
 use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
 use tracing::Level;
 
-use crate::error;
 use crate::state::AppState;
+use crate::{auth as autentikasi, error};
 
+pub mod akun;
+pub mod auth;
 pub mod beranda;
+pub mod dasbor;
+pub mod kasir;
+pub mod pengguna;
 
 /// Menyusun seluruh rute beserta middleware-nya.
 pub fn router(state: AppState) -> Router {
@@ -26,12 +31,33 @@ pub fn router(state: AppState) -> Router {
         .on_response(DefaultOnResponse::new().level(Level::INFO));
 
     Router::new()
-        .route("/", get(beranda::index))
+        // Tahap 1
         .route("/health", get(beranda::health))
         .nest_service("/static", file_statis)
+        // Tahap 2
+        .route("/", get(beranda::index))
+        .route("/login", get(auth::halaman_login).post(auth::proses_login))
+        .route("/logout", post(auth::logout))
+        .route(
+            "/akun/password",
+            get(akun::halaman_password).post(akun::ganti_password),
+        )
+        .route("/dasbor", get(dasbor::index))
+        .route("/kasir", get(kasir::layar))
+        .route("/pengguna", get(pengguna::daftar).post(pengguna::buat))
+        .route("/pengguna/baru", get(pengguna::form_baru))
+        .route("/pengguna/{id}/aktif", post(pengguna::atur_aktif))
+        .route(
+            "/pengguna/{id}/reset-password",
+            post(pengguna::reset_password),
+        )
         .fallback(error::tidak_ditemukan)
-        // Layer yang ditambahkan belakangan membungkus layer sebelumnya,
-        // jadi `trace` adalah lapisan terluar.
+        // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
+        // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
+        .layer(middleware::from_fn_with_state(
+            state.clone(),
+            autentikasi::cek_origin,
+        ))
         .layer(middleware::from_fn(error::tampilkan_error))
         .layer(trace)
         .with_state(state)
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/mod.rs dari tahap-2 -->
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
pub mod pengguna;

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

- `{id}` di path adalah parameter, dibaca handler dengan extractor `Path`.
- `cek_origin` dipasang **sebelum** `tampilkan_error` di kode, jadi berada di
  dalam lapisannya. Dengan begitu `AppError::Terlarang` dari `cek_origin` ikut
  diubah menjadi halaman 403 yang ramah.
- Modul `crate::auth` diimpor dengan nama lain (`auth as autentikasi`) karena
  nama `auth` sudah dipakai modul `routes::auth`.

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

Jika ada error, biasanya karena satu template atau satu `pub mod` terlewat.
Pesan error Askama menyebut nama template yang tidak ditemukan.

## Langkah 9 — `main.rs`: akun pemilik pertama dan tugas latar

**Ganti isi `src/main.rs`:**

<!-- beda: src/main.rs tahap-1..tahap-2 -->
```diff
@@ -4,11 +4,14 @@
 use std::time::Duration;
 
 use anyhow::Context;
+use chrono::Utc;
+use sqlx::PgPool;
 use sqlx::postgres::PgPoolOptions;
 use tokio::net::TcpListener;
 use tracing_subscriber::EnvFilter;
 
 use kasir_umkm::config::Config;
+use kasir_umkm::services;
 use kasir_umkm::{AppState, buat_app};
 
 #[tokio::main]
@@ -43,6 +46,24 @@ async fn main() -> anyhow::Result<()> {
         .await
         .context("gagal menjalankan migrasi database")?;
 
+    // Akun pemilik pertama dibuat dari .env jika tabel pengguna masih kosong.
+    let dibuat = services::auth::bootstrap_pemilik(
+        &db,
+        config.pemilik_username.as_deref(),
+        config.pemilik_password.as_deref(),
+    )
+    .await
+    .context("gagal menyiapkan akun pemilik pertama")?;
+    if dibuat {
+        tracing::warn!(
+            username = config.pemilik_username.as_deref().unwrap_or_default(),
+            "akun pemilik pertama dibuat dari .env; segera login dan ganti password-nya"
+        );
+    }
+
+    // Tugas latar: bersihkan sesi kedaluwarsa setiap jam.
+    tokio::spawn(bersihkan_sesi_berkala(db.clone()));
+
     let alamat = config.alamat_server;
     let state = AppState::baru(db, config);
     let app = buat_app(state);
@@ -61,6 +82,23 @@ async fn main() -> anyhow::Result<()> {
     Ok(())
 }
 
+/// Menghapus sesi kedaluwarsa setiap jam, selama server berjalan.
+///
+/// `tokio::spawn` menjalankan fungsi ini sebagai tugas terpisah. Karena tugas
+/// itu bisa hidup lebih lama dari `main`, ia harus memiliki datanya sendiri:
+/// itulah sebabnya pool di-clone lalu dipindahkan (`move`) ke sini.
+async fn bersihkan_sesi_berkala(db: PgPool) {
+    let mut jeda = tokio::time::interval(Duration::from_secs(60 * 60));
+    loop {
+        jeda.tick().await;
+        match services::auth::bersihkan_sesi_kedaluwarsa(&db, Utc::now()).await {
+            Ok(0) => {}
+            Ok(jumlah) => tracing::info!(jumlah, "sesi kedaluwarsa dibersihkan"),
+            Err(error) => tracing::warn!(%error, "gagal membersihkan sesi kedaluwarsa"),
+        }
+    }
+}
+
 /// Selesai saat pengguna menekan Ctrl+C atau saat Docker mengirim SIGTERM.
 ///
 /// Dengan graceful shutdown, request yang sedang berjalan diselesaikan dulu
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/main.rs</code> setelah diubah</summary>

<!-- berkas: src/main.rs dari tahap-2 -->
```rust
//! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
//! menjalankan migrasi, lalu menjalankan server sampai dihentikan.

use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use kasir_umkm::config::Config;
use kasir_umkm::services;
use kasir_umkm::{AppState, buat_app};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // File .env bersifat opsional: di produksi variabel bisa diisi langsung.
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("kasir_umkm=info,tower_http=info")),
        )
        .init();

    let config = Config::dari_env().context("konfigurasi tidak valid, periksa file .env")?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        // Jangan menunggu terlalu lama saat database mati, supaya /health
        // cepat membalas 503.
        .acquire_timeout(Duration::from_secs(3))
        .connect(&config.database_url)
        .await
        .context(
            "gagal terhubung ke database, apakah `docker compose up -d db` sudah dijalankan?",
        )?;

    // Migrasi ditanam ke binary saat kompilasi dan dijalankan setiap startup.
    // Migrasi yang sudah pernah dijalankan dilewati.
    sqlx::migrate!()
        .run(&db)
        .await
        .context("gagal menjalankan migrasi database")?;

    // Akun pemilik pertama dibuat dari .env jika tabel pengguna masih kosong.
    let dibuat = services::auth::bootstrap_pemilik(
        &db,
        config.pemilik_username.as_deref(),
        config.pemilik_password.as_deref(),
    )
    .await
    .context("gagal menyiapkan akun pemilik pertama")?;
    if dibuat {
        tracing::warn!(
            username = config.pemilik_username.as_deref().unwrap_or_default(),
            "akun pemilik pertama dibuat dari .env; segera login dan ganti password-nya"
        );
    }

    // Tugas latar: bersihkan sesi kedaluwarsa setiap jam.
    tokio::spawn(bersihkan_sesi_berkala(db.clone()));

    let alamat = config.alamat_server;
    let state = AppState::baru(db, config);
    let app = buat_app(state);

    let listener = TcpListener::bind(alamat)
        .await
        .with_context(|| format!("gagal membuka alamat {alamat}"))?;
    tracing::info!("server berjalan di http://{alamat}");

    axum::serve(listener, app)
        .with_graceful_shutdown(sinyal_berhenti())
        .await
        .context("server berhenti karena error")?;

    tracing::info!("server berhenti dengan rapi");
    Ok(())
}

/// Menghapus sesi kedaluwarsa setiap jam, selama server berjalan.
///
/// `tokio::spawn` menjalankan fungsi ini sebagai tugas terpisah. Karena tugas
/// itu bisa hidup lebih lama dari `main`, ia harus memiliki datanya sendiri:
/// itulah sebabnya pool di-clone lalu dipindahkan (`move`) ke sini.
async fn bersihkan_sesi_berkala(db: PgPool) {
    let mut jeda = tokio::time::interval(Duration::from_secs(60 * 60));
    loop {
        jeda.tick().await;
        match services::auth::bersihkan_sesi_kedaluwarsa(&db, Utc::now()).await {
            Ok(0) => {}
            Ok(jumlah) => tracing::info!(jumlah, "sesi kedaluwarsa dibersihkan"),
            Err(error) => tracing::warn!(%error, "gagal membersihkan sesi kedaluwarsa"),
        }
    }
}

/// Selesai saat pengguna menekan Ctrl+C atau saat Docker mengirim SIGTERM.
///
/// Dengan graceful shutdown, request yang sedang berjalan diselesaikan dulu
/// sebelum server benar-benar berhenti.
async fn sinyal_berhenti() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "gagal mendengarkan Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sinyal) => {
                sinyal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "gagal mendengarkan SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    // Di Windows tidak ada SIGTERM; tunggu selamanya agar hanya Ctrl+C yang berlaku.
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("sinyal berhenti diterima, menutup server...");
}
```
<!-- /berkas -->

</details>

- `bootstrap_pemilik` dipanggil setelah migrasi. `as_deref()` mengubah
  `Option<String>` menjadi `Option<&str>` tanpa menyalin.
- `tokio::spawn(bersihkan_sesi_berkala(db.clone()))` menjalankan tugas latar
  yang hidup selama server berjalan. Pool di-clone karena tugas itu harus
  memiliki salinannya sendiri.

**Periksa:** jalankan servernya dan coba alurnya.

```bash
cargo run
```

<!-- uji: cargo build -->

1. Log menampilkan peringatan `akun pemilik pertama dibuat dari .env`.
2. Buka `http://localhost:3000`; Anda diarahkan ke `/login`.
3. Masuk dengan `PEMILIK_USERNAME` dan `PEMILIK_PASSWORD` dari `.env`. Anda
   diarahkan ke `/dasbor`.
4. Buka **Pengguna** → **Tambah pengguna**. Coba kirim form kosong: semua pesan
   error tampil sekaligus. Lalu buat akun kasir.
5. Di jendela privat browser, login sebagai kasir. Anda diarahkan ke `/kasir`,
   dan membuka `/pengguna` menampilkan halaman 403.
6. Sebagai pemilik, nonaktifkan kasir itu. Barisnya berubah tanpa memuat ulang
   halaman (htmx). Refresh jendela kasir: kembali ke halaman login.

## Langkah 10 — Tes

**Ganti isi `tests/common/mod.rs`.** Helper baru untuk membuat pengguna, login,
dan mengirim form:

<!-- beda: tests/common/mod.rs tahap-1..tahap-2 -->
```diff
@@ -14,6 +14,8 @@ use sqlx::PgPool;
 use tower::ServiceExt;
 
 use kasir_umkm::config::Config;
+use kasir_umkm::models::pengguna::Peran;
+use kasir_umkm::services::pengguna::{self, PenggunaBaru};
 use kasir_umkm::{AppState, buat_app};
 
 /// Konfigurasi untuk tes. `DATABASE_URL` tidak dipakai karena pool sudah
@@ -72,3 +74,76 @@ pub async fn kirim(app: &Router, request: Request<Body>) -> Respons {
 pub fn get(uri: &str) -> Request<Body> {
     Request::builder().uri(uri).body(Body::empty()).unwrap()
 }
+
+/// Request GET dengan cookie sesi.
+pub fn get_dengan(uri: &str, cookie: &str) -> Request<Body> {
+    Request::builder()
+        .uri(uri)
+        .header("cookie", cookie)
+        .body(Body::empty())
+        .unwrap()
+}
+
+/// Request POST berisi form (`application/x-www-form-urlencoded`).
+pub fn post_form(uri: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
+    let mut builder = Request::builder()
+        .method("POST")
+        .uri(uri)
+        .header("content-type", "application/x-www-form-urlencoded");
+    if let Some(cookie) = cookie {
+        builder = builder.header("cookie", cookie);
+    }
+    builder.body(Body::from(body.to_string())).unwrap()
+}
+
+/// Menandai request seolah dikirim oleh htmx.
+pub fn htmx(mut request: Request<Body>) -> Request<Body> {
+    request
+        .headers_mut()
+        .insert("hx-request", "true".parse().unwrap());
+    request
+}
+
+/// Password yang dipakai semua akun tes.
+pub const PASSWORD_TES: &str = "password-rahasia";
+
+/// Membuat akun dengan password `PASSWORD_TES`, mengembalikan id-nya.
+pub async fn buat_pengguna(db: &PgPool, username: &str, peran: Peran) -> i64 {
+    pengguna::buat(
+        db,
+        PenggunaBaru {
+            username: username.to_string(),
+            nama: format!("Nama {username}"),
+            password: PASSWORD_TES.to_string(),
+            peran,
+        },
+    )
+    .await
+    .unwrap()
+}
+
+/// Login lewat HTTP dan mengembalikan isi header `Cookie` (`sesi=...`).
+pub async fn login(app: &Router, username: &str) -> String {
+    let body = format!("username={username}&password={PASSWORD_TES}");
+    let respons = kirim(app, post_form("/login", &body, None)).await;
+    assert_eq!(
+        respons.status,
+        StatusCode::SEE_OTHER,
+        "login {username} gagal"
+    );
+    let set_cookie = respons.header("set-cookie").expect("tidak ada set-cookie");
+    // "sesi=abc...; HttpOnly; ..." -> "sesi=abc..."
+    set_cookie.split(';').next().unwrap().to_string()
+}
+
+/// Membuat akun lalu login, mengembalikan (id, cookie).
+pub async fn masuk_sebagai(
+    db: &PgPool,
+    app: &Router,
+    username: &str,
+    peran: Peran,
+) -> (i64, String) {
+    let id = buat_pengguna(db, username, peran).await;
+    let cookie = login(app, username).await;
+    (id, cookie)
+}
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>tests/common/mod.rs</code> setelah diubah</summary>

<!-- berkas: tests/common/mod.rs dari tahap-2 -->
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
```
<!-- /berkas -->

</details>

**Hapus `tests/beranda_tahap1.rs`:**

```bash
rm tests/beranda_tahap1.rs
```

<!-- hapus: tests/beranda_tahap1.rs -->

**Buat `tests/auth.rs`:**

<!-- berkas: tests/auth.rs dari tahap-2 -->
```rust
//! Tes Tahap 2: login, sesi, bootstrap, dan hak akses (aturan 8.6).

mod common;

use axum::http::StatusCode;
use chrono::{TimeDelta, Utc};
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::{auth, pengguna};
use sqlx::PgPool;

#[sqlx::test]
async fn bootstrap_membuat_pemilik_hanya_sekali(db: PgPool) {
    let dibuat = auth::bootstrap_pemilik(&db, Some("pemilik"), Some("password-awal"))
        .await
        .unwrap();
    assert!(dibuat);

    let lagi = auth::bootstrap_pemilik(&db, Some("pemilik2"), Some("password-awal"))
        .await
        .unwrap();
    assert!(!lagi, "start kedua tidak boleh membuat akun lagi");

    let daftar = pengguna::daftar(&db).await.unwrap();
    assert_eq!(daftar.len(), 1);
    assert_eq!(daftar[0].username, "pemilik");
    assert_eq!(daftar[0].peran, Peran::Pemilik);
}

#[sqlx::test]
async fn bootstrap_gagal_jika_tabel_kosong_tanpa_variabel(db: PgPool) {
    let hasil = auth::bootstrap_pemilik(&db, None, None).await;
    assert!(matches!(hasil, Err(AppError::Internal(pesan)) if pesan.contains("PEMILIK_USERNAME")));
}

#[sqlx::test]
async fn login_berhasil_memberi_cookie_aman_dan_hanya_hash_disimpan(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "pemilik", Peran::Pemilik).await;

    let body = format!("username=pemilik&password={PASSWORD_TES}");
    let respons = kirim(&app, post_form("/login", &body, None)).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let set_cookie = respons.header("set-cookie").unwrap();
    assert!(set_cookie.starts_with("sesi="));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
    assert!(!set_cookie.contains("Secure"), "COOKIE_SECURE=false di tes");

    let token = set_cookie
        .split(';')
        .next()
        .unwrap()
        .trim_start_matches("sesi=");
    let tersimpan: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM sesi")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(tersimpan, vec![auth::hash_token(token)]);
    assert_ne!(tersimpan[0], token, "token mentah tidak boleh disimpan");
}

#[sqlx::test]
async fn login_gagal_selalu_menampilkan_pesan_umum(db: PgPool) {
    let app = app_tes(db.clone());
    let kasir_id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let pemilik_id = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    pengguna::atur_aktif(&db, pemilik_id, kasir_id, false)
        .await
        .unwrap();

    let percobaan = [
        "username=pemilik&password=salah-sekali".to_string(),
        "username=tidakada&password=apa-saja-boleh".to_string(),
        format!("username=kasir1&password={PASSWORD_TES}"), // akun nonaktif
    ];
    for body in percobaan {
        let respons = kirim(&app, post_form("/login", &body, None)).await;
        assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(respons.body.contains(auth::PESAN_LOGIN_GAGAL), "{body}");
        assert!(respons.header("set-cookie").is_none());
    }
}

#[sqlx::test]
async fn login_tidak_peka_huruf_besar_username(db: PgPool) {
    buat_pengguna(&db, "budi", Peran::Kasir).await;
    let sesi = auth::login(&db, " Budi ", PASSWORD_TES, Utc::now(), 12).await;
    assert!(sesi.is_ok());
}

#[sqlx::test]
async fn sesi_kedaluwarsa_ditolak(db: PgPool) {
    let id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let dulu = Utc::now() - TimeDelta::hours(13);
    let token = auth::buat_sesi(&db, id, dulu, 12).await.unwrap();

    let hasil = auth::pengguna_dari_token(&db, &token, Utc::now())
        .await
        .unwrap();
    assert!(hasil.is_none());

    // Sesi yang sama masih sah jika "sekarang" belum lewat 12 jam.
    let masih_sah = auth::pengguna_dari_token(&db, &token, dulu + TimeDelta::hours(11))
        .await
        .unwrap();
    assert!(masih_sah.is_some());
}

#[sqlx::test]
async fn sesi_pengguna_nonaktif_ditolak(db: PgPool) {
    let id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let token = auth::buat_sesi(&db, id, Utc::now(), 12).await.unwrap();
    // Nonaktifkan langsung lewat SQL tanpa menghapus sesi, untuk memastikan
    // pemeriksaan `aktif` di query sesi juga bekerja.
    sqlx::query("UPDATE pengguna SET aktif = FALSE WHERE id = $1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    let hasil = auth::pengguna_dari_token(&db, &token, Utc::now())
        .await
        .unwrap();
    assert!(hasil.is_none());
}

#[sqlx::test]
async fn logout_menghapus_sesi_dan_cookie(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, post_form("/logout", "", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);
    assert_eq!(respons.header("location"), Some("/login?pesan=keluar"));
    let set_cookie = respons.header("set-cookie").unwrap();
    assert!(set_cookie.starts_with("sesi=;") || set_cookie.contains("Max-Age=0"));

    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sesi")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);

    // Cookie lama tidak bisa dipakai lagi.
    let respons = kirim(&app, get_dengan("/kasir", &cookie)).await;
    assert_eq!(respons.header("location"), Some("/login"));
}

#[sqlx::test]
async fn ganti_password_menghapus_sesi_lain_saja(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let cookie_laptop = login(&app, "kasir1").await;
    let cookie_hp = login(&app, "kasir1").await;

    let body = format!(
        "password_lama={PASSWORD_TES}&password_baru=password-baru-1&ulangi_password=password-baru-1"
    );
    let respons = kirim(
        &app,
        post_form("/akun/password", &body, Some(&cookie_laptop)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    // Sesi yang dipakai untuk mengganti tetap berlaku, sesi lain terputus.
    let respons = kirim(&app, get_dengan("/kasir", &cookie_laptop)).await;
    assert_eq!(respons.status, StatusCode::OK);
    let respons = kirim(&app, get_dengan("/kasir", &cookie_hp)).await;
    assert_eq!(respons.header("location"), Some("/login"));

    // Password baru berlaku.
    assert!(
        auth::login(&db, "kasir1", "password-baru-1", Utc::now(), 12)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn ganti_password_menolak_password_lama_salah_dan_konfirmasi_beda(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let body =
        "password_lama=bukan-ini&password_baru=password-baru-1&ulangi_password=password-baru-1";
    let respons = kirim(&app, post_form("/akun/password", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Password lama salah"));

    let body = format!(
        "password_lama={PASSWORD_TES}&password_baru=password-baru-1&ulangi_password=beda-sekali"
    );
    let respons = kirim(&app, post_form("/akun/password", &body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Tidak sama dengan password baru"));
    assert!(respons.body.contains("aria-invalid=\"true\""));
}

#[sqlx::test]
async fn sesi_kedaluwarsa_dibersihkan(db: PgPool) {
    let id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let sekarang = Utc::now();
    auth::buat_sesi(&db, id, sekarang - TimeDelta::hours(20), 12)
        .await
        .unwrap();
    auth::buat_sesi(&db, id, sekarang, 12).await.unwrap();

    let terhapus = auth::bersihkan_sesi_kedaluwarsa(&db, sekarang)
        .await
        .unwrap();
    assert_eq!(terhapus, 1);
}

#[sqlx::test]
async fn tamu_diarahkan_ke_login(db: PgPool) {
    let app = app_tes(db);
    for uri in ["/", "/dasbor", "/kasir", "/pengguna", "/akun/password"] {
        let respons = kirim(&app, get(uri)).await;
        assert_eq!(respons.status, StatusCode::SEE_OTHER, "{uri}");
        assert_eq!(respons.header("location"), Some("/login"), "{uri}");
    }

    // Request htmx mendapat 200 + HX-Redirect, bukan redirect 303.
    let respons = kirim(&app, htmx(get("/pengguna"))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-redirect"), Some("/login"));
}

#[sqlx::test]
async fn beranda_mengarahkan_sesuai_peran(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/", &cookie_pemilik)).await;
    assert_eq!(respons.header("location"), Some("/dasbor"));
    let respons = kirim(&app, get_dengan("/", &cookie_kasir)).await;
    assert_eq!(respons.header("location"), Some("/kasir"));

    let respons = kirim(&app, get_dengan("/dasbor", &cookie_pemilik)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Toko Saya"));
    assert!(respons.body.contains("href=\"/pengguna\""));

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(
        !respons.body.contains("href=\"/pengguna\""),
        "navigasi kasir tidak menampilkan menu pemilik"
    );
}

#[sqlx::test]
async fn kasir_ke_rute_pemilik_mendapat_403(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    for uri in ["/pengguna", "/pengguna/baru", "/dasbor"] {
        let respons = kirim(&app, get_dengan(uri, &cookie)).await;
        assert_eq!(respons.status, StatusCode::FORBIDDEN, "{uri}");
        assert!(respons.body.contains("tidak punya akses"));
    }
    let respons = kirim(
        &app,
        post_form(
            "/pengguna",
            "username=x&nama=x&password=x&peran=kasir",
            Some(&cookie),
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn origin_berbeda_ditolak(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "pemilik", Peran::Pemilik).await;

    let body = format!("username=pemilik&password={PASSWORD_TES}");
    let mut request = post_form("/login", &body, None);
    request
        .headers_mut()
        .insert("origin", "https://situs-jahat.contoh".parse().unwrap());
    let respons = kirim(&app, request).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    // Origin yang sama dengan BASE_URL diterima.
    let mut request = post_form("/login", &body, None);
    request
        .headers_mut()
        .insert("origin", "http://localhost:3000".parse().unwrap());
    let respons = kirim(&app, request).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);
}
```
<!-- /berkas -->

Tes-tes ini menguji aturan keamanan, bukan sekadar "halaman terbuka": password
salah dan username tidak dikenal menghasilkan pesan yang sama, sesi kedaluwarsa
ditolak, logout menghapus sesi di database, dan POST dari `Origin` lain ditolak.

**Buat `tests/pengguna.rs`:**

<!-- berkas: tests/pengguna.rs dari tahap-2 -->
```rust
//! Tes Tahap 2: kelola pengguna oleh pemilik.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::{auth, pengguna};
use sqlx::PgPool;

#[sqlx::test]
async fn pemilik_menambah_kasir(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let body = "username=Kasir.Pagi&nama=Siti&password=password-kasir&peran=kasir";
    let respons = kirim(&app, post_form("/pengguna", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);
    assert_eq!(
        respons.header("location"),
        Some("/pengguna?pesan=pengguna-dibuat")
    );

    let respons = kirim(&app, get_dengan("/pengguna?pesan=pengguna-dibuat", &cookie)).await;
    assert!(
        respons.body.contains("kasir.pagi"),
        "username disimpan huruf kecil"
    );
    assert!(respons.body.contains("Akun berhasil dibuat."));

    // Kasir baru bisa login.
    assert!(
        auth::login(&db, "kasir.pagi", "password-kasir", Utc::now(), 12)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn form_pengguna_menampilkan_error_per_field(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let body = "username=ab&nama=&password=pendek&peran=admin";
    let respons = kirim(&app, post_form("/pengguna", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Username harus 3–32 karakter"));
    assert!(respons.body.contains("Wajib diisi"));
    assert!(respons.body.contains("Password minimal 8 karakter"));
    assert!(respons.body.contains("Pilih peran"));
    // Isian pengguna tidak hilang.
    assert!(respons.body.contains("value=\"ab\""));
}

#[sqlx::test]
async fn username_duplikat_menampilkan_pesan_ramah(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let body = "username=pemilik&nama=Lain&password=password-lain&peran=kasir";
    let respons = kirim(&app, post_form("/pengguna", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Username sudah dipakai"));
}

#[sqlx::test]
async fn menonaktifkan_kasir_langsung_memutus_sesinya(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (kasir_id, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);

    let uri = format!("/pengguna/{kasir_id}/aktif");
    let respons = kirim(&app, post_form(&uri, "aktif=false", Some(&cookie_pemilik))).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.header("location"), Some("/login"));
    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sesi WHERE pengguna_id = $1")
        .bind(kasir_id)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);
}

#[sqlx::test]
async fn aksi_aktif_lewat_htmx_mengirim_baris_saja(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let kasir_id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;

    let uri = format!("/pengguna/{kasir_id}/aktif");
    let respons = kirim(&app, htmx(post_form(&uri, "aktif=false", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.trim_start().starts_with("<tr"));
    assert!(respons.body.contains("Nonaktif"));
    assert!(
        !respons.body.contains("<html"),
        "partial, bukan halaman penuh"
    );

    let respons = kirim(&app, htmx(post_form(&uri, "aktif=true", Some(&cookie)))).await;
    assert!(respons.body.contains("badge-aktif"));
}

#[sqlx::test]
async fn pemilik_tidak_bisa_menonaktifkan_diri_sendiri(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik_id, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let uri = format!("/pengguna/{pemilik_id}/aktif");
    let respons = kirim(&app, post_form(&uri, "aktif=false", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        respons
            .body
            .contains("tidak bisa menonaktifkan akun sendiri")
    );

    // Lewat htmx: status 200 dan pesan diarahkan ke #pesan-htmx.
    let respons = kirim(&app, htmx(post_form(&uri, "aktif=false", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-htmx"));
}

#[sqlx::test]
async fn selalu_ada_minimal_satu_pemilik_aktif(db: PgPool) {
    let pemilik_id = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kasir_id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;

    // Andaikan pemeriksaan peran di rute terlewati, service tetap menolak.
    let hasil = pengguna::atur_aktif(&db, kasir_id, pemilik_id, false).await;
    assert!(
        matches!(hasil, Err(AppError::Konflik(pesan)) if pesan.contains("minimal satu pemilik"))
    );

    // Dengan dua pemilik aktif, salah satunya boleh dinonaktifkan.
    let pemilik2 = buat_pengguna(&db, "pemilik2", Peran::Pemilik).await;
    assert!(
        pengguna::atur_aktif(&db, pemilik_id, pemilik2, false)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn reset_password_oleh_pemilik_menghapus_sesi_target(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (kasir_id, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let uri = format!("/pengguna/{kasir_id}/reset-password");
    let respons = kirim(
        &app,
        post_form(&uri, "password_baru=pendek", Some(&cookie_pemilik)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);

    let respons = kirim(
        &app,
        post_form(
            &uri,
            "password_baru=password-baru-kasir",
            Some(&cookie_pemilik),
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.header("location"), Some("/login"));
    assert!(
        auth::login(&db, "kasir1", "password-baru-kasir", Utc::now(), 12)
            .await
            .is_ok()
    );
}
```
<!-- /berkas -->

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Tes library `18 passed`, `tests/auth.rs` `15 passed`, `tests/fondasi.rs`
`4 passed`, dan `tests/pengguna.rs` `8 passed`. Tes login agak lambat karena
setiap login menjalankan argon2.

## Langkah 11 — Pemeriksaan wajib dan commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git commit -m "Tahap 2: pengguna, login, dan hak akses"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-2` seperti di Langkah 10 bab B1. Ganti `tahap-1`
dengan `tahap-2` di ketiga tempat.

<!-- cocokkan: tahap-2 -->

## Kesalahan umum

- **`borrowed data escapes outside of function`** di `spawn_blocking`: closure
  meminjam `&str` milik pemanggil. Terima `String` dan pakai `move`.
- **`the trait bound PenggunaLogin: FromRequestParts<...> is not satisfied`**:
  `impl` ditulis untuk state yang berbeda (`FromRequestParts<S>` generik) atau
  modul `auth` belum didaftarkan di `lib.rs`.
- **Extractor `Form` bukan parameter terakhir**: `Form` membaca body, jadi harus
  paling akhir. Error-nya panjang dan menyebut `Handler<_, _>` tidak terpenuhi.
- **`expected endcall to terminate call node`**: tambahkan `{% endcall %}`.
- **Login selalu gagal atau sangat lambat di tes**: argon2 di build debug sangat
  lambat; pastikan `[profile.dev.package.argon2]` sudah ada di `Cargo.toml`.
- **`no method named hash_password found`**: impor trait-nya:
  `use argon2::password_hash::{PasswordHasher, PasswordVerifier};`. Method trait
  hanya bisa dipanggil jika trait-nya di-`use`.
- **`this function takes 3 arguments but 2 arguments were supplied`** di
  `Layout::baru`: pemanggil lama belum menyertakan `&pengguna`.

## Latihan pengembangan

Tampilkan kapan sebuah akun dibuat di tabel pengguna, dalam zona waktu toko.

Petunjuk:

1. `Pengguna` sudah punya `dibuat_pada: DateTime<Utc>`. Template butuh
   `DateTime<Tz>`. Tambahkan method di `impl Pengguna`:
   `pub fn dibuat_lokal(&self, zona: Tz) -> DateTime<Tz>` yang memakai
   `crate::util::waktu::ke_zona_toko`.
2. Tambahkan field `zona: Tz` ke `HalamanDaftarPengguna` dan `BarisPengguna`, isi
   dengan `state.config.zona_waktu`.
3. Di `_baris.html`, tambahkan kolom `{{ p.dibuat_lokal(*zona)|tanggal }}` (jangan
   lupa `use crate::views::filters;` di `routes/pengguna.rs`).
4. Tes di `tests/pengguna.rs`:

```rust
#[sqlx::test]
async fn daftar_pengguna_menampilkan_tanggal_dibuat(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let respons = kirim(&app, get_dengan("/pengguna", &cookie)).await;
    let tahun = chrono::Utc::now().format("%Y").to_string();
    assert!(respons.body.contains(&tahun));
}
```

## Titik periksa

```bash
git diff tahap-1 tahap-2 --stat
git diff tahap-1 tahap-2 -- src/auth src/services
```
