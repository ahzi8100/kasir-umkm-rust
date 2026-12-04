# B1 — Fondasi (tag `tahap-1`)

Di tahap ini kita membuat kerangka aplikasi dari folder kosong: server axum yang
terhubung ke PostgreSQL, menjalankan migrasi, merender template Askama, dan
melayani file statis. Belum ada fitur toko, tetapi semua "pipa" utamanya sudah
tersambung. Tahap-tahap berikutnya tinggal menambahkan fitur di atas pipa ini.

Bab ini paling panjang di antara bab B karena semuanya dimulai dari nol. Mulai
B2, setiap bab hanya menambah dan mengubah file.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Modul dan visibilitas (`mod`, `pub`, `use`) | `src/lib.rs`, `src/*/mod.rs` | [A9](A09-modul-dan-crate.md) |
| Struct | `Config`, `AppState`, `Layout` | [A5](A05-struct-dan-enum.md) |
| `Result` dan operator `?` | `Config::dari_sumber`, `main` | [A6](A06-error.md) |
| Error kustom dengan `thiserror` | `AppError`, `ErrorRupiah` | [A6](A06-error.md) |
| Trait `IntoResponse` | `impl IntoResponse for AppError` | [A8](A08-trait-dan-generic.md) |
| `async`/`await` dan tokio | `main`, handler | [A11](A11-async-dan-konkurensi.md) |
| `Arc` untuk state bersama | `AppState.config` | [A11](A11-async-dan-konkurensi.md) |
| Closure | `Config::dari_sumber(ambil)` | [A7](A07-koleksi-dan-iterator.md) |
| Unit test dan tes integrasi | `src/util/rupiah.rs`, `tests/` | [A12](A12-tes.md) |

Istilah web seperti request, respons, status 404, migrasi, dan htmx dijelaskan di
[A13 — Dasar web](A13-dasar-web.md). Baca bab itu dulu jika istilah-istilah
tersebut masih asing.

## Cara 1: mencoba hasil akhirnya dari tag

Jika Anda hanya ingin melihat hasil tahap ini, jalankan dari folder repo panduan:

```bash
git checkout tahap-1
cp .env.example .env
docker compose up -d db
cargo run
```

- `http://localhost:3000` menampilkan **Toko Saya** (dibaca dari tabel
  `pengaturan_toko`).
- `http://localhost:3000/health` membalas `OK`. Matikan database
  (`docker compose stop db`) dan buka lagi: balasannya `503`, tetapi server tetap
  hidup.
- `http://localhost:3000/tidak-ada` menampilkan halaman 404 yang ramah.

Sisa bab ini adalah **Cara 2**: membangun semuanya sendiri, langkah demi langkah.

## Sebelum mulai

Bagian ini berlaku untuk semua bab B. Baca sekali saja.

**Yang perlu terpasang:** Rust (bab [A1](A01-persiapan.md)), Git, dan Docker
Desktop (atau Docker Engine di Linux). Periksa dengan:

```bash
cargo --version
git --version
docker compose version
```

**Terminal.** Semua perintah di panduan ini ditulis untuk shell bash. Di Linux dan
macOS, pakai terminal biasa. Di Windows, pakai **Git Bash** (terpasang bersama
Git for Windows), bukan PowerShell atau Command Prompt. Alasannya, perintah
`git show ... > file` di PowerShell lama menyimpan file dengan encoding UTF-16
sehingga isinya rusak.

**Dua folder.** Anda akan bekerja dengan dua folder:

| Folder | Isi | Dipakai untuk |
| --- | --- | --- |
| repo panduan | hasil clone repo ini | membaca bab, menyalin file yang tidak perlu diketik |
| folder proyek Anda | dimulai kosong | tempat Anda membangun aplikasi |

Simpan lokasi repo panduan di variabel `REPO`, supaya perintah salin di panduan
bisa dipakai apa adanya. Sesuaikan path-nya dengan lokasi clone Anda:

```bash
REPO=~/kasir-umkm-rust
git -C "$REPO" tag          # harus menampilkan tahap-0 sampai tahap-9
```

Variabel ini hilang saat terminal ditutup. Jalankan baris `REPO=...` lagi setiap
kali membuka terminal baru.

**Cara membaca langkah.** Setiap langkah berisi beberapa jenis instruksi:

- **Buat `path`**: file baru. Isinya ditampilkan lengkap. Ketik sendiri bagian
  yang sedang dipelajari, dan salin sisanya.
- **Ganti isi `path`**: timpa seluruh isi file yang sudah ada dengan isi baru.
  Mulai B2, bagian yang berubah ditampilkan lebih dulu dalam format *diff*
  (baris `+` ditambahkan, baris `-` dihapus).
- **Periksa**: perintah yang harus berhasil sebelum lanjut, beserta hasil yang
  diharapkan. Jangan lanjut ke langkah berikutnya sebelum pemeriksaan lolos.
  Error yang ditumpuk jauh lebih sulit diperbaiki.

Setiap file juga bisa diambil langsung dari tag jika Anda tidak ingin
mengetiknya:

```bash
git -C "$REPO" show tahap-1:src/util/rupiah.rs > src/util/rupiah.rs
```

Gunakan cara ini secukupnya. Mengetik sendiri memang lebih lambat, tetapi
membuat Anda bertemu error compiler dan belajar membacanya.

## Langkah 1 — Proyek Cargo kosong

Buat proyek baru di luar folder repo panduan:

```bash
cd ~
cargo new kasir-umkm
cd kasir-umkm
cargo run
```

<!-- uji: cargo init --name kasir-umkm --vcs none -q && cargo run -q -->

Hasilnya `Hello, world!`. `cargo new` sudah membuat `Cargo.toml`, `src/main.rs`,
dan repo Git baru beserta `.gitignore`.

Mulai sekarang, semua perintah dijalankan dari folder `kasir-umkm` ini.

**Ganti isi `.gitignore`.** Folder `target/` berisi hasil kompilasi, dan `.env`
nanti berisi password. Keduanya tidak boleh masuk Git.

<!-- berkas: .gitignore dari tahap-1 -->
```text
/target
.env
```
<!-- /berkas -->

**Buat `.gitattributes`.** Baris pertama memaksa semua file teks memakai akhir
baris gaya Linux (LF), juga di Windows. Tanpa ini, file yang sama bisa berbeda di
dua komputer hanya karena akhir barisnya.

<!-- berkas: .gitattributes dari tahap-1 -->
```text
* text=auto eol=lf
*.png binary
*.ico binary
```
<!-- /berkas -->

## Langkah 2 — Database PostgreSQL dengan Docker

Kita tidak memasang PostgreSQL langsung di komputer. Docker menjalankannya di
dalam *container* yang mudah dinyalakan, dimatikan, dan dihapus.

**Buat `docker-compose.yml`:**

<!-- berkas: docker-compose.yml dari tahap-1 -->
```yaml
# Database PostgreSQL untuk pengembangan.
# Jalankan dengan: docker compose up -d db
services:
  db:
    image: postgres:17
    environment:
      POSTGRES_USER: kasir
      POSTGRES_PASSWORD: kasir
      POSTGRES_DB: kasir
    ports:
      - "5432:5432"
    volumes:
      - data_db:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U kasir -d kasir"]
      interval: 5s
      timeout: 5s
      retries: 10

volumes:
  data_db:
```
<!-- /berkas -->

- `image: postgres:17`: PostgreSQL versi 17 dari Docker Hub.
- `environment`: nama pengguna, password, dan nama database. Nilai `kasir` ini
  hanya untuk pengembangan di komputer sendiri.
- `ports`: port 5432 di container dibuka di port 5432 komputer Anda, jadi
  aplikasi bisa terhubung lewat `localhost:5432`.
- `volumes`: data disimpan di volume `data_db`, sehingga tidak hilang saat
  container dibuat ulang.
- `healthcheck`: Docker memeriksa apakah database sudah siap menerima koneksi.

**Buat `.env.example`.** File ini berisi daftar konfigurasi aplikasi beserta
penjelasannya. File ini di-commit sebagai contoh. Salinannya, `.env`, berisi nilai
yang dipakai sungguhan dan tidak di-commit.

<!-- berkas: .env.example dari tahap-1 -->
```bash
# Salin file ini menjadi .env lalu sesuaikan isinya.
# .env tidak pernah di-commit karena bisa berisi rahasia.

# Wajib: alamat database PostgreSQL.
DATABASE_URL=postgres://kasir:kasir@localhost:5432/kasir

# Alamat dan port yang didengarkan server.
ALAMAT_SERVER=0.0.0.0:3000

# URL publik aplikasi, dipakai untuk cek header Origin.
BASE_URL=http://localhost:3000

# Zona waktu toko: Asia/Jakarta (WIB), Asia/Makassar (WITA), Asia/Jayapura (WIT).
ZONA_WAKTU=Asia/Jakarta

# Masa berlaku sesi login, dalam jam.
LAMA_SESI_JAM=12

# true di produksi (HTTPS), false saat pengembangan di http://localhost.
COOKIE_SECURE=false

# Akun pemilik pertama. Hanya dipakai jika tabel pengguna masih kosong.
# Password minimal 8 karakter; segera ganti setelah login pertama.
PEMILIK_USERNAME=pemilik
PEMILIK_PASSWORD=ganti-password-ini

# Lokasi folder file statis.
STATIC_DIR=static

# Tingkat log.
RUST_LOG=kasir_umkm=debug,tower_http=info
```
<!-- /berkas -->

Salin menjadi `.env` lalu nyalakan database:

```bash
cp .env.example .env
docker compose up -d db
docker compose ps
```

**Periksa:** kolom STATUS untuk service `db` menunjukkan `healthy`. Jika masih
`starting`, tunggu beberapa detik lalu jalankan `docker compose ps` lagi.

## Langkah 3 — Fungsi bantu: format Rupiah dan waktu

Kita mulai dari bagian yang paling sederhana dan tidak bergantung pada apa pun:
fungsi bantu di folder `src/util/`. Urutan "dari bawah ke atas" seperti ini
membuat setiap langkah bisa dikompilasi dan dites sendiri.

**Ganti isi `Cargo.toml`.** Tambahkan tiga dependency pertama:

<!-- berkas: Cargo.toml manual -->
```toml
[package]
name = "kasir-umkm"
version = "0.1.0"
edition = "2024"

[dependencies]
chrono = "0.4.45"
chrono-tz = "0.10.4"
thiserror = "2.0.21"
```
<!-- /berkas -->

- `chrono`: tanggal dan waktu.
- `chrono-tz`: daftar zona waktu, misalnya `Asia/Jakarta`.
- `thiserror`: membuat tipe error sendiri dengan mudah (bab [A6](A06-error.md)).

**Salin `Cargo.lock` dari repo.** `Cargo.toml` hanya menyebut versi minimal,
misalnya `chrono = "0.4.45"` berarti "0.4.45 atau versi 0.4.x yang lebih baru".
Versi persis yang dipakai dicatat Cargo di `Cargo.lock`. Dengan menyalin
`Cargo.lock` dari repo, Anda memakai versi yang sama persis dengan panduan ini,
sehingga hasil kompilasinya juga sama:

```bash
git -C "$REPO" show tahap-1:Cargo.lock > Cargo.lock
```

<!-- salin: Cargo.lock dari tahap-1 -->

Lakukan ini **setiap kali** `Cargo.toml` diganti. Cargo otomatis membuang dari
`Cargo.lock` crate yang belum dipakai `Cargo.toml` Anda.

**Ganti isi `src/lib.rs`** (file baru; `cargo new` hanya membuat `main.rs`):

<!-- berkas: src/lib.rs manual -->
```rust
//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

pub mod util;
```
<!-- /berkas -->

Proyek ini punya dua *crate* dalam satu paket: **library** (`src/lib.rs`) yang
berisi seluruh logika, dan **program** (`src/main.rs`) yang hanya menyalakan
server. Pemisahan ini membuat tes di folder `tests/` bisa memakai library
tanpa menjalankan server. `pub mod util;` berarti "ada modul bernama `util`,
cari isinya di `src/util/mod.rs`, dan modul ini boleh dipakai dari luar".

Komentar `//!` di baris pertama adalah dokumentasi modul. Di proyek ini setiap
file `.rs` diawali komentar seperti itu.

**Buat `src/util/mod.rs`:**

<!-- berkas: src/util/mod.rs dari tahap-1 -->
```rust
//! Fungsi bantu kecil yang dipakai banyak bagian aplikasi.

pub mod rupiah;
pub mod waktu;
```
<!-- /berkas -->

**Buat `src/util/rupiah.rs`:**

<!-- berkas: src/util/rupiah.rs dari tahap-1 -->
```rust
//! Format dan parse uang Rupiah.
//!
//! Uang selalu disimpan sebagai `i64` berisi Rupiah utuh, tidak pernah `f64`,
//! karena bilangan pecahan biner tidak bisa menyimpan semua nilai desimal
//! dengan tepat (misalnya `0.1 + 0.2 != 0.3`).

/// Mengubah angka Rupiah menjadi teks tampilan.
///
/// `12500` menjadi `Rp12.500`, dan `-2500` menjadi `-Rp2.500`.
pub fn format_rupiah(nilai: i64) -> String {
    // `unsigned_abs()` dipakai karena `i64::MIN.abs()` akan overflow:
    // nilai positif terbesar `i64` satu lebih kecil dari nilai negatif terkecilnya.
    let angka = nilai.unsigned_abs().to_string();
    let panjang = angka.len();

    let mut hasil = String::with_capacity(panjang + panjang / 3);
    for (i, c) in angka.chars().enumerate() {
        // Sisipkan titik setiap tiga digit, dihitung dari kanan.
        if i > 0 && (panjang - i).is_multiple_of(3) {
            hasil.push('.');
        }
        hasil.push(c);
    }

    if nilai < 0 {
        format!("-Rp{hasil}")
    } else {
        format!("Rp{hasil}")
    }
}

/// Alasan teks uang tidak bisa dibaca.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ErrorRupiah {
    #[error("Wajib diisi")]
    Kosong,
    #[error("Jangan memakai koma; tulis misalnya 12500 atau 12.500")]
    Koma,
    #[error("Tidak boleh negatif")]
    Negatif,
    #[error("Harus berupa angka, misalnya 12500 atau 12.500")]
    BukanAngka,
    #[error("Nilainya terlalu besar")]
    TerlaluBesar,
}

/// Membaca teks uang dari form.
///
/// Menerima `12500`, `12.500`, atau `Rp 12.500`. Awalan `Rp`, spasi, dan titik
/// dibuang lalu sisanya di-parse. Koma dan nilai negatif ditolak.
pub fn parse_rupiah(teks: &str) -> Result<i64, ErrorRupiah> {
    let teks = teks.trim();
    if teks.is_empty() {
        return Err(ErrorRupiah::Kosong);
    }
    if teks.contains(',') {
        return Err(ErrorRupiah::Koma);
    }
    if teks.contains('-') {
        return Err(ErrorRupiah::Negatif);
    }

    let tanpa_rp = teks.replace("Rp", "").replace("rp", "").replace("RP", "");
    let angka: String = tanpa_rp
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect();

    if angka.is_empty() {
        return Err(ErrorRupiah::Kosong);
    }
    if !angka.chars().all(|c| c.is_ascii_digit()) {
        return Err(ErrorRupiah::BukanAngka);
    }
    // Semua karakter sudah pasti digit, jadi satu-satunya kemungkinan gagal
    // adalah angka yang terlalu besar untuk `i64`.
    angka.parse::<i64>().map_err(|_| ErrorRupiah::TerlaluBesar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rupiah_sesuai_contoh() {
        assert_eq!(format_rupiah(0), "Rp0");
        assert_eq!(format_rupiah(500), "Rp500");
        assert_eq!(format_rupiah(1000), "Rp1.000");
        assert_eq!(format_rupiah(12500), "Rp12.500");
        assert_eq!(format_rupiah(1500000), "Rp1.500.000");
        assert_eq!(format_rupiah(-2500), "-Rp2.500");
        assert_eq!(format_rupiah(-100), "-Rp100");
    }

    #[test]
    fn format_rupiah_nilai_ekstrem_tidak_panik() {
        assert_eq!(format_rupiah(i64::MAX), "Rp9.223.372.036.854.775.807");
        assert_eq!(format_rupiah(i64::MIN), "-Rp9.223.372.036.854.775.808");
    }

    #[test]
    fn parse_rupiah_menerima_berbagai_bentuk() {
        assert_eq!(parse_rupiah("12500"), Ok(12500));
        assert_eq!(parse_rupiah("12.500"), Ok(12500));
        assert_eq!(parse_rupiah("Rp 12.500"), Ok(12500));
        assert_eq!(parse_rupiah("Rp12.500"), Ok(12500));
        assert_eq!(parse_rupiah("  rp 1.000.000 "), Ok(1_000_000));
        assert_eq!(parse_rupiah("0"), Ok(0));
    }

    #[test]
    fn parse_rupiah_menolak_input_salah() {
        assert_eq!(parse_rupiah(""), Err(ErrorRupiah::Kosong));
        assert_eq!(parse_rupiah("Rp"), Err(ErrorRupiah::Kosong));
        assert_eq!(parse_rupiah("12,5"), Err(ErrorRupiah::Koma));
        assert_eq!(parse_rupiah("-2500"), Err(ErrorRupiah::Negatif));
        assert_eq!(parse_rupiah("dua ribu"), Err(ErrorRupiah::BukanAngka));
        assert_eq!(parse_rupiah("1e5"), Err(ErrorRupiah::BukanAngka));
        assert_eq!(
            parse_rupiah("99999999999999999999"),
            Err(ErrorRupiah::TerlaluBesar)
        );
    }
}
```
<!-- /berkas -->

Yang perlu diperhatikan:

- Uang **selalu** `i64` berisi Rupiah utuh. `f64` tidak bisa menyimpan semua
  nilai desimal dengan tepat, sehingga lama-lama total belanja bisa meleset (bab
  [A2](A02-variabel-dan-tipe.md)).
- `format_rupiah` memakai `unsigned_abs()` karena `i64::MIN.abs()` akan
  overflow: nilai positif terbesar `i64` satu lebih kecil dari nilai negatif
  terkecilnya. Tes `format_rupiah_nilai_ekstrem_tidak_panik` memeriksa kasus
  itu.
- `(panjang - i).is_multiple_of(3)` menyisipkan titik setiap tiga digit,
  dihitung dari kanan.
- `parse_rupiah` mengembalikan `Result<i64, ErrorRupiah>`. Setiap varian
  `ErrorRupiah` membawa pesan untuk pengguna lewat atribut `#[error("...")]`.
- Tes unit ada di bagian bawah file yang sama, di dalam `#[cfg(test)] mod tests`
  (bab [A12](A12-tes.md)).

**Buat `src/util/waktu.rs`:**

<!-- berkas: src/util/waktu.rs dari tahap-1 -->
```rust
//! Konversi dan format waktu.
//!
//! Waktu disimpan di database dalam UTC (`TIMESTAMPTZ`), lalu dikonversi ke
//! zona waktu toko hanya saat ditampilkan atau dikelompokkan per hari.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;

/// Mengubah waktu UTC ke zona waktu toko, siap dikirim ke template.
pub fn ke_zona_toko(waktu: DateTime<Utc>, zona: Tz) -> DateTime<Tz> {
    waktu.with_timezone(&zona)
}

/// Format tampilan standar aplikasi, misalnya `04/12/2026 08:37`.
pub fn format_tanggal(waktu: &DateTime<Tz>) -> String {
    waktu.format("%d/%m/%Y %H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn utc_dikonversi_ke_wib_saat_ditampilkan() {
        // 17.30 UTC tanggal 3 sama dengan 00.30 WIB tanggal 4.
        let utc = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
        let wib = ke_zona_toko(utc, chrono_tz::Asia::Jakarta);
        assert_eq!(format_tanggal(&wib), "04/12/2026 00:30");
    }
}
```
<!-- /berkas -->

Waktu selalu disimpan dalam UTC dan baru diubah ke zona waktu toko saat
ditampilkan. Toko di Makassar (WITA) dan di Jakarta (WIB) memakai kode yang sama;
yang berbeda hanya pengaturan `ZONA_WAKTU`.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Cargo menampilkan beberapa baris `test result`, satu untuk setiap kelompok tes.
Baris pertama (tes library) berbunyi `test result: ok. 5 passed`: empat tes
Rupiah dan satu tes waktu. Baris lain berbunyi `0 passed` karena `main.rs` dan
*doc-test* (contoh kode di komentar dokumentasi) belum punya tes.

Jika ada error, baca pesannya dari atas (bab [A1](A01-persiapan.md)). Penyebab
paling sering adalah salah ketik nama file atau lupa `pub mod`.

## Langkah 4 — Konfigurasi dari environment

Aplikasi membaca pengaturannya (alamat database, zona waktu, dan lainnya) dari
*environment variable*, yang saat pengembangan diisi dari file `.env`.

**Ganti isi `Cargo.toml`:** tambahkan `anyhow`, crate untuk error dengan pesan
yang jelas di kode startup.

<!-- berkas: Cargo.toml manual -->
```toml
[package]
name = "kasir-umkm"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1.0.105"
chrono = "0.4.45"
chrono-tz = "0.10.4"
thiserror = "2.0.21"
```
<!-- /berkas -->

Salin lagi `Cargo.lock` dari repo (perintahnya sama dengan Langkah 3).

<!-- salin: Cargo.lock dari tahap-1 -->

**Ganti isi `src/lib.rs`:** tambahkan `pub mod config;`.

<!-- berkas: src/lib.rs manual -->
```rust
//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

pub mod config;
pub mod util;
```
<!-- /berkas -->

**Buat `src/config.rs`:**

<!-- berkas: src/config.rs dari tahap-1 -->
```rust
//! Membaca dan memvalidasi konfigurasi aplikasi dari environment (`.env`).
//!
//! Aplikasi sengaja gagal start dengan pesan jelas jika ada variabel wajib yang
//! hilang atau tidak valid, supaya kesalahan konfigurasi ketahuan sejak awal.

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, bail};
use chrono_tz::Tz;

/// Seluruh konfigurasi aplikasi yang sudah divalidasi.
///
/// Sengaja tidak memakai `#[derive(Debug)]`: struct ini menyimpan password
/// pemilik, dan kita tidak mau password itu ikut tercetak ke log.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub alamat_server: SocketAddr,
    /// URL publik tanpa garis miring di akhir, misalnya `http://localhost:3000`.
    pub base_url: String,
    pub zona_waktu: Tz,
    pub lama_sesi_jam: i64,
    pub cookie_secure: bool,
    pub pemilik_username: Option<String>,
    pub pemilik_password: Option<String>,
    pub static_dir: PathBuf,
}

impl Config {
    /// Membaca konfigurasi dari variabel environment proses.
    pub fn dari_env() -> anyhow::Result<Config> {
        Config::dari_sumber(|nama| std::env::var(nama).ok())
    }

    /// Membaca konfigurasi dari sumber apa pun.
    ///
    /// `ambil` adalah closure yang menerima nama variabel dan mengembalikan
    /// nilainya. Dengan cara ini tes bisa memberi nilai dari `HashMap` tanpa
    /// mengubah environment proses yang dipakai bersama oleh semua tes.
    pub fn dari_sumber(ambil: impl Fn(&str) -> Option<String>) -> anyhow::Result<Config> {
        // Nilai kosong ("") diperlakukan sama dengan tidak diisi.
        let baca = |nama: &str| {
            ambil(nama)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let database_url = baca("DATABASE_URL").context("DATABASE_URL wajib diisi")?;

        let alamat_server: SocketAddr = baca("ALAMAT_SERVER")
            .unwrap_or_else(|| "0.0.0.0:3000".to_string())
            .parse()
            .context("ALAMAT_SERVER harus berbentuk host:port, misalnya 0.0.0.0:3000")?;

        let base_url = baca("BASE_URL").unwrap_or_else(|| "http://localhost:3000".to_string());
        if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
            bail!("BASE_URL harus diawali http:// atau https://");
        }
        let base_url = base_url.trim_end_matches('/').to_string();

        let zona_waktu: Tz = baca("ZONA_WAKTU")
            .unwrap_or_else(|| "Asia/Jakarta".to_string())
            .parse()
            .map_err(|_| anyhow::anyhow!("ZONA_WAKTU tidak dikenal, contoh: Asia/Jakarta"))?;

        let lama_sesi_jam: i64 = baca("LAMA_SESI_JAM")
            .unwrap_or_else(|| "12".to_string())
            .parse()
            .context("LAMA_SESI_JAM harus berupa angka jam")?;
        if !(1..=720).contains(&lama_sesi_jam) {
            bail!("LAMA_SESI_JAM harus antara 1 dan 720 jam");
        }

        let cookie_secure = match baca("COOKIE_SECURE").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => bail!("COOKIE_SECURE harus bernilai true atau false"),
        };

        let pemilik_username = baca("PEMILIK_USERNAME");
        let pemilik_password = baca("PEMILIK_PASSWORD");
        if let Some(password) = &pemilik_password
            && password.chars().count() < 8
        {
            bail!("PEMILIK_PASSWORD minimal 8 karakter");
        }

        let static_dir = PathBuf::from(baca("STATIC_DIR").unwrap_or_else(|| "static".to_string()));

        Ok(Config {
            database_url,
            alamat_server,
            base_url,
            zona_waktu,
            lama_sesi_jam,
            cookie_secure,
            pemilik_username,
            pemilik_password,
            static_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn dari_map(pasangan: &[(&str, &str)]) -> anyhow::Result<Config> {
        let map: HashMap<String, String> = pasangan
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::dari_sumber(|nama| map.get(nama).cloned())
    }

    #[test]
    fn nilai_bawaan_dipakai_jika_tidak_diisi() {
        let config = dari_map(&[("DATABASE_URL", "postgres://a@b/c")]).unwrap();
        assert_eq!(config.alamat_server.to_string(), "0.0.0.0:3000");
        assert_eq!(config.base_url, "http://localhost:3000");
        assert_eq!(config.zona_waktu, chrono_tz::Asia::Jakarta);
        assert_eq!(config.lama_sesi_jam, 12);
        assert!(!config.cookie_secure);
        assert!(config.pemilik_username.is_none());
    }

    #[test]
    fn database_url_wajib() {
        let error = dari_map(&[]).err().unwrap();
        assert!(error.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn nilai_tidak_valid_ditolak() {
        let dasar = ("DATABASE_URL", "postgres://a@b/c");
        assert!(dari_map(&[dasar, ("ZONA_WAKTU", "Mars/Olympus")]).is_err());
        assert!(dari_map(&[dasar, ("LAMA_SESI_JAM", "0")]).is_err());
        assert!(dari_map(&[dasar, ("COOKIE_SECURE", "ya")]).is_err());
        assert!(dari_map(&[dasar, ("BASE_URL", "localhost")]).is_err());
        assert!(dari_map(&[dasar, ("PEMILIK_PASSWORD", "pendek")]).is_err());
    }

    #[test]
    fn base_url_tanpa_garis_miring_akhir() {
        let config = dari_map(&[
            ("DATABASE_URL", "postgres://a@b/c"),
            ("BASE_URL", "https://toko.contoh.id/"),
        ])
        .unwrap();
        assert_eq!(config.base_url, "https://toko.contoh.id");
    }
}
```
<!-- /berkas -->

Yang perlu diperhatikan:

- Semua variabel dibaca **sekali** saat startup lalu divalidasi. Jika ada yang
  salah, aplikasi menolak start dengan pesan yang jelas, bukan error aneh di
  tengah jalan.
- `dari_sumber` menerima **closure** `ambil` (bab
  [A7](A07-koleksi-dan-iterator.md)). Di aplikasi, closure itu membaca
  environment (`dari_env`); di tes, closure membaca `HashMap`. Tes tidak perlu
  mengubah environment proses, yang dipakai bersama oleh semua tes yang berjalan
  paralel.
- `.context("...")` dari `anyhow` mengubah `None` atau error menjadi error
  dengan pesan yang jelas. `bail!("...")` langsung mengembalikan error. `anyhow`
  cocok untuk kode startup: kita hanya perlu pesan yang bagus, bukan jenis error
  yang bisa di-`match`.
- `Config` sengaja **tidak** memakai `#[derive(Debug)]` karena menyimpan
  password pemilik. Tanpa `Debug`, password tidak bisa tercetak ke log secara
  tidak sengaja.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Hasilnya `test result: ok. 9 passed`: empat tes baru dari `config.rs`.

## Langkah 5 — Tampilan dan error: `views.rs`, `error.rs`, dan template dasar

Langkah ini menyiapkan dua hal yang dipakai setiap halaman: cara merender
template HTML, dan cara mengubah error menjadi halaman yang ramah. Keduanya
saling memakai (`error.rs` merender halaman error, `views.rs` mengembalikan
`AppError`), jadi dibuat bersamaan.

**Ganti isi `Cargo.toml`:**

<!-- berkas: Cargo.toml manual -->
```toml
[package]
name = "kasir-umkm"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1.0.105"
askama = "0.16.1"
axum = "0.8.9"
chrono = "0.4.45"
chrono-tz = "0.10.4"
sqlx = { version = "0.9.1", features = ["runtime-tokio", "tls-rustls", "postgres", "chrono", "migrate", "macros"] }
thiserror = "2.0.21"
tracing = "0.1.44"
```
<!-- /berkas -->

- `askama`: template HTML yang diperiksa saat kompilasi.
- `axum`: framework web.
- `sqlx`: akses PostgreSQL. Daftar `features` memilih bagian yang dipakai:
  runtime tokio, TLS, driver PostgreSQL, dukungan tipe `chrono`, dan migrasi.
- `tracing`: menulis log.

Salin lagi `Cargo.lock` dari repo. Kompilasi berikutnya akan lama (beberapa
menit) karena Cargo mengunduh dan mengompilasi puluhan crate. Kompilasi
selanjutnya jauh lebih cepat.

<!-- salin: Cargo.lock dari tahap-1 -->

**Buat template dasar.** Template Askama disimpan di folder `templates/` di root
proyek (sejajar dengan `src/`). Sintaksnya mirip Jinja: `{{ nilai }}` untuk
menampilkan nilai, `{% if %}`, `{% for %}`, `{% block %}`, dan `{% include %}`.

**Buat `templates/base.html`**, kerangka yang dipakai semua halaman:

<!-- berkas: templates/base.html dari tahap-1 -->
```html
<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  {#- Matikan fitur eval htmx agar Content-Security-Policy ketat bisa dipakai. #}
  <meta name="htmx-config" content='{"allowEval":false,"includeIndicatorStyles":false}'>
  <title>{{ layout.judul }} · Kasir UMKM</title>
  <link rel="stylesheet" href="/static/vendor/pico.min.css">
  <link rel="stylesheet" href="/static/app.css">
  <script src="/static/vendor/htmx.min.js" defer></script>
  <script src="/static/app.js" defer></script>
</head>
<body>
  {% include "komponen/nav.html" %}
  <main class="container">
    {% include "komponen/pesan.html" %}
    <div id="pesan-htmx" aria-live="polite"></div>
    {% block konten %}{% endblock %}
  </main>
  <div id="notifikasi" aria-live="assertive"></div>
</body>
</html>
```
<!-- /berkas -->

- `{% block konten %}{% endblock %}` adalah lubang yang diisi halaman turunan.
- Meta `htmx-config` mematikan fitur *eval* htmx. Dengan begitu, di Tahap 7 kita
  bisa memasang Content-Security-Policy yang melarang JavaScript inline.
- `{#- ... #}` adalah komentar template; tidak ikut terkirim ke browser.

**Buat `templates/komponen/nav.html`** (menu atas, nanti bertambah):

<!-- berkas: templates/komponen/nav.html dari tahap-1 -->
```html
<header class="container">
  <nav>
    <ul>
      <li><a href="/" class="merek"><strong>Kasir UMKM</strong></a></li>
    </ul>
  </nav>
</header>
```
<!-- /berkas -->

**Buat `templates/komponen/pesan.html`** (pesan sukses atau gagal di atas
halaman):

<!-- berkas: templates/komponen/pesan.html dari tahap-1 -->
```html
{% if let Some(pesan) = layout.pesan %}
<article class="pesan pesan-{{ pesan.jenis }}" role="status">{{ pesan.teks }}</article>
{% endif %}
```
<!-- /berkas -->

`{% if let Some(pesan) = layout.pesan %}` adalah pola `if let` Rust yang dipakai
langsung di template (bab [A5](A05-struct-dan-enum.md)).

**Buat `templates/komponen/pesan_htmx.html`:**

<!-- berkas: templates/komponen/pesan_htmx.html dari tahap-1 -->
```html
<article class="pesan pesan-gagal" role="alert">{{ pesan }}</article>
```
<!-- /berkas -->

**Buat `templates/error.html`:**

<!-- berkas: templates/error.html dari tahap-1 -->
```html
{% extends "base.html" %}
{% block konten %}
<article class="halaman-error">
  <header><strong>{{ kode }}</strong> · {{ layout.judul }}</header>
  <p>{{ pesan }}</p>
  <footer><a href="/" role="button">Kembali ke beranda</a></footer>
</article>
{% endblock %}
```
<!-- /berkas -->

**Buat `src/views.rs`:**

<!-- berkas: src/views.rs dari tahap-1 -->
```rust
//! Bantuan merender template Askama, data layout bersama, dan filter kustom.

use askama::Template;
use axum::http::HeaderMap;
use axum::response::Html;

use crate::error::AppError;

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

/// Data yang dibutuhkan `base.html` di setiap halaman.
pub struct Layout {
    pub judul: String,
    /// Nama menu yang sedang aktif, misalnya `produk`, untuk menandai navigasi.
    pub menu: &'static str,
    pub pesan: Option<Pesan>,
}

impl Layout {
    /// Layout untuk halaman biasa.
    pub fn baru(judul: impl Into<String>, menu: &'static str) -> Layout {
        Layout {
            judul: judul.into(),
            menu,
            pesan: None,
        }
    }

    /// Layout untuk halaman tanpa menu aktif, misalnya halaman error.
    pub fn tamu(judul: impl Into<String>) -> Layout {
        Layout::baru(judul, "")
    }

    /// Menambahkan pesan dari kode `?pesan=`, jika kodenya dikenal.
    pub fn dengan_pesan(mut self, kode: Option<&str>) -> Layout {
        self.pesan = kode.and_then(pesan_dari_kode);
        self
    }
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

Yang perlu diperhatikan:

- `render(template: &impl Template)` menerima struct halaman apa pun (bab
  [A8](A08-trait-dan-generic.md)), lalu mengubahnya menjadi `Html<String>`.
  Operator `?` mengubah `askama::Error` menjadi `AppError` secara otomatis.
- Template Askama dicek saat kompilasi. Salah ketik nama field adalah error
  compiler, bukan error saat aplikasi berjalan.
- `pesan_dari_kode` memetakan kode di URL (`?pesan=produk-dibuat`) ke teks
  tetap. Daftarnya sudah memuat kode untuk tahap-tahap berikutnya. Teks pesan
  tidak pernah diambil dari URL, supaya orang lain tidak bisa membuat tautan yang
  menampilkan pesan palsu.
- Filter kustom `rupiah` dan `tanggal` ada di modul `views::filters`. Askama
  mencari filter kustom di path `filters::nama`, jadi file yang templatenya
  memakai filter harus menulis `use crate::views::filters;`.
- `T: Borrow<i64>` adalah *trait bound* (bab [A8](A08-trait-dan-generic.md)):
  filter menerima `i64` maupun `&i64`, karena Askama kadang meneruskan nilai dan
  kadang referensinya.

**Buat `src/error.rs`:**

<!-- berkas: src/error.rs dari tahap-1 -->
```rust
//! Tipe error aplikasi (`AppError`) dan cara mengubahnya menjadi respons HTTP.
//!
//! Handler cukup mengembalikan `Result<_, AppError>` dan memakai `?`.
//! Pengubahan menjadi respons dikerjakan dua langkah:
//!
//! 1. `impl IntoResponse for AppError` membuat respons sederhana dan
//!    menitipkan informasi error di *extensions* respons.
//! 2. Middleware [`tampilkan_error`] membaca titipan itu. Middleware bisa melihat
//!    header request, sehingga tahu apakah request datang dari htmx atau dari
//!    browser biasa, lalu membentuk respons akhir sesuai tabel di bagian 6
//!    dokumen perancangan.

use askama::Template;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::views::{self, Layout};

/// Semua jenis kegagalan yang bisa terjadi saat melayani request.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("belum login")]
    BelumLogin,
    #[error("akses ditolak")]
    Terlarang,
    #[error("data tidak ditemukan")]
    TidakDitemukan,
    /// Input tidak valid; pesannya aman ditampilkan ke pengguna.
    #[error("{0}")]
    Validasi(String),
    /// Aksi bertentangan dengan keadaan data, misalnya stok tidak cukup.
    #[error("{0}")]
    Konflik(String),
    /// `#[from]` membuat `?` otomatis mengubah `sqlx::Error` menjadi `AppError`.
    #[error("error database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("error template: {0}")]
    Template(#[from] askama::Error),
    #[error("error internal: {0}")]
    Internal(String),
}

/// Pesan umum untuk error server. Detail error hanya ditulis ke log.
const PESAN_ERROR_SERVER: &str = "Terjadi kesalahan di server. Silakan coba lagi.";

/// Kelompok error menurut cara menampilkannya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JenisError {
    BelumLogin,
    Terlarang,
    TidakDitemukan,
    Validasi,
    Server,
}

/// Informasi error yang dititipkan di extensions respons untuk middleware.
#[derive(Debug, Clone)]
struct ErrorTertunda {
    jenis: JenisError,
    pesan: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (jenis, pesan) = match self {
            AppError::BelumLogin => (
                JenisError::BelumLogin,
                "Silakan login terlebih dahulu.".to_string(),
            ),
            AppError::Terlarang => (
                JenisError::Terlarang,
                "Anda tidak punya akses ke halaman ini.".to_string(),
            ),
            AppError::TidakDitemukan => (
                JenisError::TidakDitemukan,
                "Halaman atau data yang dicari tidak ditemukan.".to_string(),
            ),
            AppError::Validasi(pesan) | AppError::Konflik(pesan) => (JenisError::Validasi, pesan),
            AppError::Database(error) => {
                tracing::error!(%error, "error database");
                (JenisError::Server, PESAN_ERROR_SERVER.to_string())
            }
            AppError::Template(error) => {
                tracing::error!(%error, "error template");
                (JenisError::Server, PESAN_ERROR_SERVER.to_string())
            }
            AppError::Internal(error) => {
                tracing::error!(%error, "error internal");
                (JenisError::Server, PESAN_ERROR_SERVER.to_string())
            }
        };

        let mut respons = (status_untuk(jenis), pesan.clone()).into_response();
        respons
            .extensions_mut()
            .insert(ErrorTertunda { jenis, pesan });
        respons
    }
}

fn status_untuk(jenis: JenisError) -> StatusCode {
    match jenis {
        JenisError::BelumLogin => StatusCode::SEE_OTHER,
        JenisError::Terlarang => StatusCode::FORBIDDEN,
        JenisError::TidakDitemukan => StatusCode::NOT_FOUND,
        JenisError::Validasi => StatusCode::UNPROCESSABLE_ENTITY,
        JenisError::Server => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Halaman error ramah untuk 403, 404, 422, dan 500.
#[derive(Template)]
#[template(path = "error.html")]
struct HalamanError {
    layout: Layout,
    kode: u16,
    pesan: String,
}

/// Potongan pesan untuk request htmx yang gagal validasi.
#[derive(Template)]
#[template(path = "komponen/pesan_htmx.html")]
struct PesanHtmx {
    pesan: String,
}

/// Middleware yang mengubah `AppError` menjadi respons akhir.
pub async fn tampilkan_error(request: Request, next: Next) -> Response {
    let htmx = views::adalah_htmx(request.headers());
    let respons = next.run(request).await;

    match respons.extensions().get::<ErrorTertunda>().cloned() {
        Some(error) => respons_error(error, htmx),
        None => respons,
    }
}

fn respons_error(error: ErrorTertunda, htmx: bool) -> Response {
    match (error.jenis, htmx) {
        (JenisError::BelumLogin, false) => Redirect::to("/login").into_response(),
        (JenisError::BelumLogin, true) => {
            // htmx tidak mengikuti redirect 303 sebagai pindah halaman,
            // jadi kita minta htmx sendiri yang pindah ke /login.
            let mut respons = StatusCode::OK.into_response();
            respons
                .headers_mut()
                .insert("HX-Redirect", HeaderValue::from_static("/login"));
            respons
        }
        (JenisError::Validasi, true) => {
            // Status 200 karena htmx secara bawaan tidak menukar isi respons 4xx/5xx.
            // Pesan diarahkan ke kotak #pesan-htmx yang ada di setiap halaman.
            let body = PesanHtmx {
                pesan: error.pesan.clone(),
            }
            .render()
            .unwrap_or(error.pesan);
            let mut respons = Html(body).into_response();
            let headers = respons.headers_mut();
            headers.insert("HX-Retarget", HeaderValue::from_static("#pesan-htmx"));
            headers.insert("HX-Reswap", HeaderValue::from_static("innerHTML"));
            respons
        }
        (jenis, true) => {
            // Teks biasa; app.js menampilkannya sebagai notifikasi.
            let mut respons = (status_untuk(jenis), error.pesan).into_response();
            respons.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            );
            respons
        }
        (jenis, false) => {
            let status = status_untuk(jenis);
            let judul = match jenis {
                JenisError::Terlarang => "Akses ditolak",
                JenisError::TidakDitemukan => "Tidak ditemukan",
                JenisError::Validasi => "Permintaan tidak bisa diproses",
                _ => "Terjadi kesalahan",
            };
            let halaman = HalamanError {
                layout: Layout::tamu(judul),
                kode: status.as_u16(),
                pesan: error.pesan.clone(),
            };
            match halaman.render() {
                Ok(html) => (status, Html(html)).into_response(),
                Err(_) => (status, error.pesan).into_response(),
            }
        }
    }
}

/// Handler untuk rute yang tidak terdaftar.
pub async fn tidak_ditemukan() -> AppError {
    AppError::TidakDitemukan
}
```
<!-- /berkas -->

Semua handler nanti mengembalikan `Result<_, AppError>`. Dengan `#[from]`, operator
`?` otomatis mengubah `sqlx::Error` menjadi `AppError::Database` dan
`askama::Error` menjadi `AppError::Template`.

Masalahnya, respons yang benar bergantung pada request. Request htmx yang belum
login harus dibalas header `HX-Redirect`, sedangkan request biasa dibalas
redirect 303. Padahal `IntoResponse::into_response(self)` tidak bisa melihat
request. Solusinya dua langkah:

1. `into_response` membuat respons sederhana dan menitipkan `ErrorTertunda` di
   `extensions` respons (tempat menyimpan data tambahan yang tidak ikut terkirim).
2. Middleware `tampilkan_error` membaca header request **sebelum** memanggil
   handler, lalu memeriksa titipan itu setelah handler selesai, dan membentuk
   respons akhir lewat `respons_error`.

`respons_error` memakai `match` pada pasangan `(jenis, htmx)`, sehingga setiap
kombinasi punya cabang sendiri dan compiler memastikan tidak ada yang terlewat.

Error server (`Database`, `Template`, `Internal`) ditulis lengkap ke log, tetapi
pengguna hanya melihat pesan umum. Detail error bisa membocorkan struktur database
ke orang yang tidak berhak.

**Ganti isi `src/lib.rs`:**

<!-- berkas: src/lib.rs manual -->
```rust
//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

pub mod config;
pub mod error;
pub mod util;
pub mod views;
```
<!-- /berkas -->

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Kompilasi pertama dengan axum dan sqlx memakan waktu beberapa menit. Hasilnya
tetap `9 passed`, karena langkah ini belum menambah tes. Yang penting: tidak ada
error dan tidak ada `warning`.

## Langkah 6 — Migrasi, model, service, dan state

Sekarang bagian yang berhubungan dengan database.

**Buat `migrations/0001_pengaturan.sql`.** Migrasi adalah file SQL bernomor yang
membentuk struktur database. sqlx menjalankannya berurutan dan mencatat mana yang
sudah dijalankan, jadi setiap file hanya dijalankan sekali.

<!-- berkas: migrations/0001_pengaturan.sql dari tahap-1 -->
```sql
-- Identitas toko dan pengaturan struk. Tabel ini selalu berisi tepat satu baris (id = 1).
CREATE TABLE pengaturan_toko (
    id              SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    nama_toko       TEXT NOT NULL DEFAULT 'Toko Saya',
    alamat          TEXT NOT NULL DEFAULT '',
    telepon         TEXT NOT NULL DEFAULT '',
    catatan_struk   TEXT NOT NULL DEFAULT 'Terima kasih atas kunjungan Anda',
    lebar_struk_mm  SMALLINT NOT NULL DEFAULT 58 CHECK (lebar_struk_mm IN (58, 80)),
    diperbarui_pada TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO pengaturan_toko (id) VALUES (1);
```
<!-- /berkas -->

`CHECK (id = 1)` membuat tabel ini hanya bisa berisi satu baris. Aturan seperti
ini dijaga database, jadi tetap berlaku walaupun kode aplikasi lalai.

Satu aturan penting: **migrasi yang sudah pernah dijalankan tidak boleh diubah.**
Jika perlu perubahan, buat file migrasi baru dengan nomor berikutnya.

**Buat `build.rs`** di root proyek (sejajar dengan `Cargo.toml`):

<!-- berkas: build.rs dari tahap-1 -->
```rust
//! Skrip build: minta Cargo mengompilasi ulang jika folder `migrations/` berubah.
//!
//! Makro `sqlx::migrate!()` menanam file migrasi ke dalam binary saat kompilasi.
//! Tanpa baris di bawah, menambah file migrasi baru tanpa mengubah kode Rust
//! tidak memicu kompilasi ulang, sehingga migrasi baru tidak ikut terpasang.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
```
<!-- /berkas -->

`build.rs` adalah program kecil yang dijalankan Cargo sebelum mengompilasi
proyek. Di sini tugasnya hanya satu: memberi tahu Cargo untuk mengompilasi ulang
jika folder `migrations/` berubah.

**Buat `src/models/mod.rs`** dan **`src/models/pengaturan.rs`.** Model adalah
struct yang mewakili baris tabel.

<!-- berkas: src/models/mod.rs dari tahap-1 -->
```rust
//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod pengaturan;
```
<!-- /berkas -->

<!-- berkas: src/models/pengaturan.rs dari tahap-1 -->
```rust
//! Data pengaturan toko (tabel `pengaturan_toko`).

use chrono::{DateTime, Utc};

/// Identitas toko dan pengaturan struk. Hanya ada satu baris di database.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PengaturanToko {
    pub nama_toko: String,
    pub alamat: String,
    pub telepon: String,
    pub catatan_struk: String,
    pub lebar_struk_mm: i16,
    pub diperbarui_pada: DateTime<Utc>,
}
```
<!-- /berkas -->

`#[derive(sqlx::FromRow)]` membuat sqlx bisa mengisi struct ini dari hasil query:
setiap kolom dicocokkan dengan field bernama sama.

**Buat `src/services/mod.rs`** dan **`src/services/pengaturan.rs`.** Service
berisi logika dan SQL. Hanya lapisan ini yang boleh menulis SQL.

<!-- berkas: src/services/mod.rs dari tahap-1 -->
```rust
//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod pengaturan;

/// Memastikan database bisa dihubungi, dipakai oleh `GET /health`.
pub async fn cek_database(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(db).await?;
    Ok(())
}
```
<!-- /berkas -->

<!-- berkas: src/services/pengaturan.rs dari tahap-1 -->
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
```
<!-- /berkas -->

- `sqlx::query_as::<_, PengaturanToko>(...)` menjalankan query dan mengubah
  hasilnya menjadi `PengaturanToko`.
- Teks SQL-nya teks tetap. Nilai dari pengguna selalu dikirim lewat parameter
  `$1`, `$2`, dan seterusnya, tidak pernah dirangkai ke dalam teks SQL (bab
  [A10](A10-lifetime.md) dan [B3](B03-produk.md)).
- `db: &PgPool` adalah pinjaman *pool* koneksi database (bab
  [A4](A04-ownership.md)). Pool menyimpan beberapa koneksi yang dipakai
  bergantian oleh banyak request.

**Buat `src/state.rs`:**

<!-- berkas: src/state.rs dari tahap-1 -->
```rust
//! State bersama yang bisa dipakai setiap handler.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;

/// Data yang dibagikan ke semua request.
///
/// axum meng-clone state ini untuk setiap request, jadi isinya harus murah
/// di-clone. `PgPool` sudah berisi `Arc` di dalamnya, sedangkan `Config`
/// kita bungkus dengan `Arc` agar clone hanya menambah penghitung referensi,
/// bukan menyalin seluruh isi konfigurasi.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn baru(db: PgPool, config: Config) -> AppState {
        AppState {
            db,
            config: Arc::new(config),
        }
    }
}
```
<!-- /berkas -->

axum meng-clone state untuk setiap request. `PgPool` sudah murah di-clone
(di dalamnya ada `Arc`). `Config` kita bungkus `Arc` agar clone hanya menambah
penghitung referensi, bukan menyalin semua string di dalamnya (bab
[A11](A11-async-dan-konkurensi.md)).

**Ganti isi `src/lib.rs`:**

<!-- berkas: src/lib.rs manual -->
```rust
//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

pub mod config;
pub mod error;
pub mod models;
pub mod services;
pub mod state;
pub mod util;
pub mod views;

pub use state::AppState;
```
<!-- /berkas -->

`pub use state::AppState;` membuat `AppState` bisa ditulis sebagai
`kasir_umkm::AppState`, tidak perlu `kasir_umkm::state::AppState`.

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

`cargo check` hanya memeriksa kode tanpa membuat program, jadi lebih cepat dari
`cargo build`. Hasilnya `Finished` tanpa error dan tanpa `warning`.

## Langkah 7 — Rute pertama dan file statis

**Ganti isi `Cargo.toml`:** tambahkan `tower-http`, kumpulan middleware HTTP
untuk melayani file statis dan mencatat request ke log.

<!-- berkas: Cargo.toml manual -->
```toml
[package]
name = "kasir-umkm"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1.0.105"
askama = "0.16.1"
axum = "0.8.9"
chrono = "0.4.45"
chrono-tz = "0.10.4"
sqlx = { version = "0.9.1", features = ["runtime-tokio", "tls-rustls", "postgres", "chrono", "migrate", "macros"] }
thiserror = "2.0.21"
tower-http = { version = "0.7.1", features = ["fs", "trace", "set-header", "timeout", "limit"] }
tracing = "0.1.44"
```
<!-- /berkas -->

Salin lagi `Cargo.lock` dari repo.

<!-- salin: Cargo.lock dari tahap-1 -->

**File statis.** Buat folder `static/vendor/`, lalu ambil dua file pihak ketiga:
htmx 2.0.11 dan Pico CSS 2.1.1. Cara termudah adalah menyalinnya dari repo:

```bash
mkdir -p static/vendor
git -C "$REPO" show tahap-1:static/vendor/htmx.min.js > static/vendor/htmx.min.js
git -C "$REPO" show tahap-1:static/vendor/pico.min.css > static/vendor/pico.min.css
```

<!-- salin: static/vendor/htmx.min.js dari tahap-1 -->
<!-- salin: static/vendor/pico.min.css dari tahap-1 -->

Keduanya juga bisa diunduh dari situs resminya. Pastikan versinya sama:

```bash
curl -L -o static/vendor/htmx.min.js https://unpkg.com/htmx.org@2.0.11/dist/htmx.min.js
curl -L -o static/vendor/pico.min.css https://cdn.jsdelivr.net/npm/@picocss/pico@2.1.1/css/pico.min.css
```

File pihak ketiga disimpan di repo, bukan dimuat dari CDN saat aplikasi
berjalan. Dengan begitu aplikasi tetap jalan walaupun internet toko sedang
bermasalah.

**Buat `static/app.css`**, sedikit gaya tambahan di atas Pico:

<!-- berkas: static/app.css dari tahap-1 -->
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
```
<!-- /berkas -->

**Buat `static/app.js`.** Ini satu-satunya JavaScript buatan sendiri di proyek.
Isinya sudah mencakup perilaku untuk tahap-tahap berikutnya (notifikasi error
htmx, tombol cetak, dan pintasan keyboard layar kasir). Untuk sekarang, cukup
salin; bagian-bagiannya dibahas saat dipakai di [B5](B05-kasir.md).

<!-- berkas: static/app.js dari tahap-1 -->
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

Aturan proyek: tidak ada JavaScript *inline* di template (tanpa `onclick`, tanpa
`<script>` berisi kode). Semua JavaScript ada di `static/app.js`.

**Buat `templates/beranda/index.html`:**

<!-- berkas: templates/beranda/index.html dari tahap-1 -->
```html
{% extends "base.html" %}
{% block konten %}
<hgroup>
  <h1>{{ nama_toko }}</h1>
  <p>Aplikasi kasir dan stok sudah berjalan.</p>
</hgroup>
{% endblock %}
```
<!-- /berkas -->

`{% extends "base.html" %}` berarti halaman ini memakai kerangka `base.html` dan
hanya mengisi `{% block konten %}`.

**Buat `src/routes/beranda.rs`**, handler pertama:

<!-- berkas: src/routes/beranda.rs dari tahap-1 -->
```rust
//! Beranda dan pemeriksaan kesehatan aplikasi.

use askama::Template;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::error::AppError;
use crate::services;
use crate::state::AppState;
use crate::views::{Layout, render};

/// Beranda sementara: menampilkan nama toko dari database.
#[derive(Template)]
#[template(path = "beranda/index.html")]
struct HalamanBeranda {
    layout: Layout,
    nama_toko: String,
}

/// `GET /`
pub async fn index(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanBeranda {
        layout: Layout::baru("Beranda", "beranda"),
        nama_toko: pengaturan.nama_toko,
    })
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

- **Handler** adalah fungsi `async` yang menerima bagian-bagian request dan
  mengembalikan respons.
- `State(state): State<AppState>` adalah *extractor*: axum mengambil state
  aplikasi dan memberikannya ke handler. Bentuk `State(state)` di posisi
  parameter adalah *pattern* yang langsung membongkar isinya.
- `index` mengembalikan `Result<impl IntoResponse, AppError>`. Jika
  `services::pengaturan::ambil` gagal, `?` mengembalikan error, lalu middleware
  dari Langkah 5 mengubahnya menjadi halaman error.
- `health` tidak memakai `?` karena gagal menghubungi database bukan error di
  sini, melainkan jawaban yang diharapkan: status 503.

**Buat `src/routes/mod.rs`**, daftar semua rute:

<!-- berkas: src/routes/mod.rs dari tahap-1 -->
```rust
//! Daftar rute aplikasi dan middleware yang membungkusnya.
//!
//! Lapisan `routes` membaca input, memeriksa hak akses, memanggil service, lalu
//! merender template. Lapisan ini tidak menulis SQL.

use axum::Router;
use axum::middleware;
use axum::routing::get;
use tower_http::services::ServeDir;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::error;
use crate::state::AppState;

pub mod beranda;

/// Menyusun seluruh rute beserta middleware-nya.
pub fn router(state: AppState) -> Router {
    let file_statis = ServeDir::new(&state.config.static_dir);

    // Mencatat setiap request (metode, path, status, durasi) di level INFO.
    // Header tidak ikut dicatat, sehingga cookie sesi tidak masuk log.
    let trace = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    Router::new()
        .route("/", get(beranda::index))
        .route("/health", get(beranda::health))
        .nest_service("/static", file_statis)
        .fallback(error::tidak_ditemukan)
        // Layer yang ditambahkan belakangan membungkus layer sebelumnya,
        // jadi `trace` adalah lapisan terluar.
        .layer(middleware::from_fn(error::tampilkan_error))
        .layer(trace)
        .with_state(state)
}
```
<!-- /berkas -->

- `.route("/", get(beranda::index))`: request `GET /` ditangani
  `beranda::index`.
- `.nest_service("/static", file_statis)`: semua path yang diawali `/static`
  dilayani dari folder `static/`.
- `.fallback(...)`: path yang tidak terdaftar dijawab halaman 404.
- **Urutan `.layer()` penting.** Layer yang ditambahkan belakangan membungkus
  layer sebelumnya, jadi `trace` adalah lapisan terluar dan mencatat semuanya,
  termasuk hasil dari `tampilkan_error`.

**Ganti isi `src/lib.rs`** dengan versi lengkap Tahap 1:

<!-- berkas: src/lib.rs dari tahap-1 -->
```rust
//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

use axum::Router;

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

`buat_app` dipakai oleh `main.rs` saat server berjalan dan juga oleh tes HTTP.
Dengan begitu tes menguji router yang sama persis dengan aplikasi sungguhan.

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

## Langkah 8 — `main.rs`: menyalakan server

**Ganti isi `Cargo.toml`** dengan versi lengkap Tahap 1:

<!-- berkas: Cargo.toml dari tahap-1 -->
```toml
[package]
name = "kasir-umkm"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1.0.105"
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
```
<!-- /berkas -->

Dependency baru dan gunanya:

- `tokio`: *runtime* async yang menjalankan server (bab
  [A11](A11-async-dan-konkurensi.md)).
- `dotenvy`: membaca file `.env`.
- `tracing-subscriber`: menampilkan log ke terminal.
- `tower`: dipakai tes untuk mengirim request ke router tanpa membuka port.
- `serde`, `rand`, `sha2`, `hex`: belum dipakai sekarang. Keempatnya disiapkan
  untuk Tahap 2 (form dan sesi login). Cargo tidak memberi peringatan untuk
  keempatnya karena crate-crate itu sudah ikut terpasang sebagai dependency
  axum dan sqlx.
- `[dev-dependencies]`: crate yang hanya dipakai saat tes. `http-body-util`
  membaca isi respons di tes.

Salin lagi `Cargo.lock` dari repo.

<!-- salin: Cargo.lock dari tahap-1 -->

**Ganti isi `src/main.rs`:**

<!-- berkas: src/main.rs dari tahap-1 -->
```rust
//! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
//! menjalankan migrasi, lalu menjalankan server sampai dihentikan.

use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use kasir_umkm::config::Config;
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

Urutan startup:

1. Baca `.env` (opsional; di produksi variabel diisi langsung).
2. Siapkan log. `RUST_LOG` di `.env` mengatur seberapa banyak log yang tampil.
3. Baca dan validasi konfigurasi. `.context(...)` menambah petunjuk jika gagal.
4. Buat pool database. `acquire_timeout` 3 detik membuat `/health` cepat
   membalas 503 saat database mati, bukan menunggu lama.
5. Jalankan migrasi. `sqlx::migrate!()` menanam isi folder `migrations/` ke
   dalam program saat kompilasi.
6. Buka port lalu jalankan server sampai dihentikan.

`with_graceful_shutdown(sinyal_berhenti())` membuat Ctrl+C tidak langsung
memutus request yang sedang berjalan. `#[cfg(unix)]` dan `#[cfg(not(unix))]`
memilih kode yang dikompilasi sesuai sistem operasi: Windows tidak punya sinyal
SIGTERM.

**Periksa:** jalankan servernya.

```bash
cargo run
```

<!-- uji: cargo build -->

Log terakhir berbunyi `server berjalan di http://0.0.0.0:3000`. Buka di browser:

- `http://localhost:3000` menampilkan **Toko Saya**, nama toko bawaan dari
  migrasi.
- `http://localhost:3000/health` menampilkan `OK`.
- `http://localhost:3000/tidak-ada` menampilkan halaman "Tidak ditemukan".
- Di terminal, setiap request tercatat beserta status dan durasinya.

Coba juga matikan database dengan `docker compose stop db` dari terminal lain.
`/health` kini menampilkan `DATABASE TIDAK TERSEDIA` dengan status 503, dan
server tetap hidup. Nyalakan lagi dengan `docker compose start db`.

Hentikan server dengan Ctrl+C. Log terakhir berbunyi
`server berhenti dengan rapi`.

## Langkah 9 — Tes integrasi

Tes unit di Langkah 3 dan 4 menguji fungsi satu per satu. Tes integrasi menguji
aplikasi dari luar: mengirim request HTTP dan memeriksa responsnya.

**Buat `tests/common/mod.rs`**, helper yang dipakai semua file tes:

<!-- berkas: tests/common/mod.rs dari tahap-1 -->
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
```
<!-- /berkas -->

- File ini ditulis sebagai `tests/common/mod.rs`, bukan `tests/common.rs`. Dengan
  begitu Cargo tidak menganggapnya file tes sendiri.
- `kirim` memanggil router dengan `oneshot`, seperti server sungguhan
  memanggilnya, tanpa membuka port jaringan.
- `#![allow(dead_code)]` di atas file: tidak setiap file tes memakai setiap
  helper.

**Buat `tests/fondasi.rs`:**

<!-- berkas: tests/fondasi.rs dari tahap-1 -->
```rust
//! Tes Tahap 1: beranda, health check, file statis, dan halaman 404.

mod common;

use axum::http::StatusCode;
use common::{app_tes, get, kirim};
use sqlx::PgPool;

#[sqlx::test]
async fn health_membalas_ok_jika_database_hidup(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/health")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.body, "OK");
}

#[sqlx::test]
async fn health_membalas_503_jika_database_mati(db: PgPool) {
    let app = app_tes(db.clone());
    // Menutup pool meniru database yang tidak bisa dihubungi.
    db.close().await;
    let respons = kirim(&app, get("/health")).await;
    assert_eq!(respons.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[sqlx::test]
async fn file_statis_bisa_diunduh(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/static/vendor/htmx.min.js")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("htmx"));
}

#[sqlx::test]
async fn rute_tidak_dikenal_menampilkan_halaman_404(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/tidak-ada")).await;
    assert_eq!(respons.status, StatusCode::NOT_FOUND);
    assert!(respons.body.contains("tidak ditemukan"));
}
```
<!-- /berkas -->

`#[sqlx::test]` membuat database baru untuk setiap tes, menjalankan migrasi, lalu
memberikan pool-nya sebagai parameter `db`. Setelah tes selesai, database itu
dihapus. Tes tidak saling mengganggu walaupun berjalan paralel. Karena itu
database Docker harus menyala dan `DATABASE_URL` harus ada di `.env`.

**Buat `tests/beranda_tahap1.rs`**, tes sementara untuk beranda Tahap 1 (dihapus
di Tahap 2, saat beranda berubah menjadi pengalih ke halaman login):

<!-- berkas: tests/beranda_tahap1.rs dari tahap-1 -->
```rust
//! Tes beranda sementara Tahap 1.

mod common;

use axum::http::StatusCode;
use common::{app_tes, get, kirim};
use sqlx::PgPool;

#[sqlx::test]
async fn beranda_menampilkan_nama_toko(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Toko Saya"));
}
```
<!-- /berkas -->

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Kini ada lima baris `test result`, berurutan: tes unit di library (`9 passed`),
`main.rs` (`0 passed`), `tests/beranda_tahap1.rs` (`1 passed`),
`tests/fondasi.rs` (`4 passed`), dan doc-test (`0 passed`). Nama setiap kelompok
tertulis di baris `Running ...` di atasnya.

## Langkah 10 — Tiga pemeriksaan wajib dan commit

Setiap tahap ditutup dengan tiga pemeriksaan yang sama:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

1. `cargo fmt --all -- --check` memeriksa format kode. Jika gagal, jalankan
   `cargo fmt --all` untuk merapikannya otomatis.
2. `cargo clippy --all-targets -- -D warnings` memeriksa ratusan pola kode yang
   bisa diperbaiki. `-D warnings` membuat setiap peringatan dianggap error.
3. `cargo test` menjalankan semua tes.

Jika ketiganya lolos, simpan pekerjaan Anda:

```bash
git add -A
git commit -m "Tahap 1: fondasi"
```

**Bandingkan dengan tag.** Untuk memastikan hasil Anda sama dengan panduan,
ekstrak tag `tahap-1` ke folder sementara lalu bandingkan:

```bash
mkdir -p /tmp/tahap-1
git -C "$REPO" archive tahap-1 | tar -x -C /tmp/tahap-1
diff -r -q --exclude=target --exclude=.git --exclude=.env --exclude=docs \
  --exclude=latihan-rust --exclude=CLAUDE.md --exclude=README.md . /tmp/tahap-1
```

<!-- cocokkan: tahap-1 -->

Tidak ada keluaran berarti semua file sama persis. Jika ada baris
`Files ... differ`, lihat bedanya dengan `diff` tanpa `-q`, misalnya
`diff src/error.rs /tmp/tahap-1/src/error.rs`. Perbedaan yang Anda sengaja
(komentar sendiri, misalnya) tentu tidak masalah.

`README.md` dan `CLAUDE.md` di repo panduan adalah dokumen proyek ini dan tidak
perlu Anda buat.

## Kesalahan umum

- **`the name 'rupiah' is defined multiple times`**: `#[askama::filter_fn]`
  membuat item bernama sama dengan fungsinya. Jika di modul yang sama ada
  `use crate::util::rupiah;`, namanya bentrok. Impor fungsinya saja:
  `use crate::util::rupiah::format_rupiah;`.
- **`template not found`** saat kompilasi: file template tidak ada di folder
  `templates/` di root proyek, atau path di `#[template(path = "...")]` salah
  ketik.
- **`DATABASE_URL must be set`** saat `cargo test`: database belum menyala atau
  `.env` belum dibuat. Jalankan `docker compose up -d db` dan `cp .env.example .env`.
- **`error communicating with database: Connection refused`** saat `cargo run`:
  sama seperti di atas.
- **Migrasi baru tidak terpasang**: pastikan `build.rs` ada, lalu `cargo build`.
- **`warning: unused dependency`**: ada dependency di `Cargo.toml` yang belum
  dipakai kode. Pastikan `Cargo.toml` Anda sama dengan versi di langkah yang
  sedang dikerjakan.
- **`manual implementation of .is_multiple_of()`** dari clippy: ganti
  `x % 3 == 0` dengan `x.is_multiple_of(3)`.

## Latihan pengembangan

Tambahkan filter Askama `ribuan` yang menampilkan angka dengan pemisah ribuan
tanpa awalan `Rp` (misalnya untuk jumlah stok besar: `12500` → `12.500`).

Petunjuk:

1. Di `src/util/rupiah.rs`, pisahkan bagian penyisipan titik dari
   `format_rupiah` menjadi fungsi `pub fn format_ribuan(nilai: i64) -> String`,
   lalu panggil fungsi itu dari `format_rupiah`.
2. Daftarkan filter `ribuan` di `views::filters` dengan pola yang sama seperti
   `rupiah`.
3. Tambahkan tes ini di `src/util/rupiah.rs`, lalu jalankan `cargo test rupiah`:

```rust
#[test]
fn format_ribuan_tanpa_rp() {
    assert_eq!(format_ribuan(0), "0");
    assert_eq!(format_ribuan(12500), "12.500");
    assert_eq!(format_ribuan(-1500000), "-1.500.000");
}
```

## Titik periksa

Pembaca Cara 1 bisa melihat semua perubahan tahap ini dari repo panduan:

```bash
git diff tahap-0 tahap-1 --stat
git diff tahap-0 tahap-1 -- src/
```
