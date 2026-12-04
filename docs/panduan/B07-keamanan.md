# B7 — Pengerasan kualitas dan keamanan (tag `tahap-7`)

Fiturnya sudah lengkap. Tahap ini tidak menambah halaman. Yang ditambahkan adalah
perlindungan: header keamanan, pembatas login, batas ukuran dan waktu request,
halaman error untuk semua jenis kegagalan, dan tes yang memastikan setiap rute
hanya bisa dibuka oleh peran yang berhak.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| `Arc<T>`: satu data dipakai bersama oleh banyak pemilik | `AppState::batas_login` | [A11](A11-async-dan-konkurensi.md) |
| `Mutex<T>`: hanya satu thread yang boleh mengubah data pada satu waktu | `BatasLogin::gagal` | [A11](A11-async-dan-konkurensi.md) |
| Middleware sebagai `Layer` dan `Service` (tower) | `routes::router` | [A8](A08-trait-dan-generic.md) |
| `HashMap::entry` dan `Vec::retain` | `BatasLogin::izinkan` | [A7](A07-koleksi-dan-iterator.md) |
| Tes berbasis tabel | `tests/akses.rs` | [A12](A12-tes.md) |
| `const` dan pattern matching dengan konstanta | `STATUS_TIMEOUT` di `penolakan_luar` | [A5](A05-struct-dan-enum.md) |

Header HTTP dan cara browser memakainya dijelaskan di
[A13 — Dasar web](A13-dasar-web.md).

## Cara 1: mencoba hasil akhirnya dari tag

```bash
git checkout tahap-7
cargo run
curl -I http://localhost:3000/login
```

Hasil `curl -I` memuat tiga header baru:

```text
content-security-policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; form-action 'self'
x-content-type-options: nosniff
referrer-policy: same-origin
```

Coba juga:

- Login dengan password salah 5 kali. Percobaan ke-6 ditolak dengan pesan
  "Terlalu banyak percobaan, coba lagi nanti", walaupun password-nya benar.
- Buka `/transaksi/abc` atau `/static/tidak-ada.css`. Hasilnya halaman error
  berbahasa Indonesia, bukan teks Inggris polos.

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B6](B06-laporan.md). Untuk
mulai dari bab ini saja, ikuti petunjuk "Cara 2" di [B2](B02-login.md) dengan
tag `tahap-6`. Tahap ini tidak menambah dependency, migrasi, maupun template.

## Langkah 1 — Pembatas login dengan `Arc<Mutex<...>>`

Masalahnya: banyak request berjalan bersamaan di banyak thread, dan semuanya harus
melihat serta mengubah **satu** catatan percobaan login yang sama.

**Buat `src/services/batas_login.rs`:**

<!-- berkas: src/services/batas_login.rs dari tahap-7 -->
```rust
//! Pembatas login gagal: maksimal 5 kali per username dalam 15 menit.
//!
//! Catatan disimpan di memori, bukan di database. Untuk toko kecil dengan satu
//! server ini cukup; catatan hilang saat server restart, dan itu tidak masalah
//! karena tujuannya hanya memperlambat orang yang menebak-nebak password.
//!
//! Struct ini dipakai bersama oleh banyak request sekaligus, jadi datanya
//! dibungkus `Mutex`: hanya satu request yang boleh mengubahnya pada satu waktu.
//! `AppState` menyimpannya di dalam `Arc` agar semua request memakai objek yang sama.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, TimeDelta, Utc};

/// Banyak percobaan login yang belum berhasil dalam satu jendela waktu.
pub const MAKS_GAGAL: usize = 5;

/// Lebar jendela waktu, dalam menit.
pub const JENDELA_MENIT: i64 = 15;

pub const PESAN_TERBLOKIR: &str = "Terlalu banyak percobaan, coba lagi nanti";

type CatatanGagal = HashMap<String, Vec<DateTime<Utc>>>;

#[derive(Debug, Default)]
pub struct BatasLogin {
    /// Waktu percobaan login yang belum berhasil, per username (huruf kecil).
    gagal: Mutex<CatatanGagal>,
}

impl BatasLogin {
    pub fn baru() -> BatasLogin {
        BatasLogin::default()
    }

    /// Username disamakan seperti saat login, agar "Kasir1" dan "kasir1 "
    /// dihitung sebagai orang yang sama.
    fn kunci(username: &str) -> String {
        username.trim().to_lowercase()
    }

    /// Mengunci catatan. Jika thread lain panic saat memegang kunci, Mutex
    /// menjadi "poisoned"; datanya tetap kita pakai, karena paling buruk hanya
    /// satu catatan gagal yang hilang. Dengan begitu tidak perlu `unwrap()`.
    fn catatan(&self) -> MutexGuard<'_, CatatanGagal> {
        self.gagal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn batas_lama(sekarang: DateTime<Utc>) -> DateTime<Utc> {
        sekarang - TimeDelta::minutes(JENDELA_MENIT)
    }

    /// Mencatat satu percobaan login untuk username ini, lalu mengembalikan
    /// `true` jika percobaan itu boleh dilanjutkan ke pemeriksaan password.
    ///
    /// Percobaan dicatat *sebelum* password diperiksa, dan baru dihapus jika
    /// login berhasil ([`BatasLogin::reset`]). Pemeriksaan dan pencatatan terjadi
    /// selama satu kali memegang kunci `Mutex`. Jika keduanya dipisah (periksa
    /// dulu, catat setelah password ternyata salah), 20 request yang datang
    /// bersamaan bisa lolos pemeriksaan semuanya sebelum satu pun tercatat.
    pub fn izinkan(&self, username: &str, sekarang: DateTime<Utc>) -> bool {
        let batas = Self::batas_lama(sekarang);
        let mut catatan = self.catatan();
        let waktu = catatan.entry(Self::kunci(username)).or_default();
        waktu.retain(|w| *w > batas);
        if waktu.len() >= MAKS_GAGAL {
            return false;
        }
        waktu.push(sekarang);
        true
    }

    /// Login berhasil menghapus catatan percobaan username itu.
    pub fn reset(&self, username: &str) {
        self.catatan().remove(&Self::kunci(username));
    }

    /// Membuang catatan yang sudah lewat jendela waktu, agar memori tidak terus
    /// bertambah. Dipanggil tugas latar setiap jam. Mengembalikan sisa username.
    pub fn bersihkan(&self, sekarang: DateTime<Utc>) -> usize {
        let batas = Self::batas_lama(sekarang);
        let mut catatan = self.catatan();
        catatan.retain(|_, waktu| {
            waktu.retain(|w| *w > batas);
            !waktu.is_empty()
        });
        catatan.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::sync::Arc;

    fn jam(menit: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 4, 8, 0, 0).unwrap() + TimeDelta::minutes(menit)
    }

    #[test]
    fn ditolak_setelah_lima_percobaan() {
        let batas = BatasLogin::baru();
        for i in 0..5 {
            assert!(batas.izinkan("kasir1", jam(i)), "percobaan ke-{}", i + 1);
        }
        // Huruf besar dan spasi tetap dihitung sebagai username yang sama.
        assert!(!batas.izinkan(" Kasir1 ", jam(5)));
        // Username lain tidak ikut terblokir.
        assert!(batas.izinkan("pemilik", jam(5)));
    }

    #[test]
    fn blokir_berakhir_setelah_15_menit() {
        let batas = BatasLogin::baru();
        for _ in 0..5 {
            batas.izinkan("kasir1", jam(0));
        }
        assert!(!batas.izinkan("kasir1", jam(14)));
        assert!(batas.izinkan("kasir1", jam(15)));
    }

    #[test]
    fn reset_dan_bersihkan() {
        let batas = BatasLogin::baru();
        for _ in 0..5 {
            batas.izinkan("a", jam(0));
        }
        batas.reset("a");
        assert!(batas.izinkan("a", jam(1)));
        batas.izinkan("b", jam(10));
        // Menit 17: percobaan a (menit 1) sudah lewat 15 menit, b (menit 10) belum.
        assert_eq!(batas.bersihkan(jam(17)), 1);
        assert_eq!(batas.bersihkan(jam(30)), 0);
    }

    #[test]
    fn percobaan_bersamaan_tetap_dibatasi() {
        // 20 thread mencoba login bersamaan; hanya 5 yang boleh lanjut.
        let batas = Arc::new(BatasLogin::baru());
        let thread: Vec<_> = (0..20)
            .map(|_| {
                let batas = Arc::clone(&batas);
                std::thread::spawn(move || batas.izinkan("kasir1", jam(0)))
            })
            .collect();
        let diizinkan = thread
            .into_iter()
            .map(|t| t.join().unwrap())
            .filter(|&boleh| boleh)
            .count();
        assert_eq!(diizinkan, MAKS_GAGAL);
    }
}
```
<!-- /berkas -->

**`Mutex` dan guard-nya.** `Arc` hanya memberi akses baca bersama. Untuk mengubah
isi, kita mengunci `Mutex`; thread lain yang ingin mengunci harus menunggu sampai
kunci dilepas.

```rust
// src/services/batas_login.rs
fn catatan(&self) -> MutexGuard<'_, CatatanGagal> {
    self.gagal.lock().unwrap_or_else(PoisonError::into_inner)
}
```

- `lock()` mengembalikan `Result`. Hasilnya `Err` hanya jika thread lain panic
  saat memegang kunci (Mutex menjadi *poisoned*). Kita tetap memakai datanya
  (`into_inner`), karena paling buruk satu catatan hilang. Dengan begitu tidak
  ada `unwrap()`.
- `MutexGuard` adalah tanda bahwa kita sedang memegang kunci. Kunci dilepas
  otomatis saat guard keluar dari scope. Tidak ada `unlock()` yang bisa terlupa.
- `'_` di `MutexGuard<'_, ...>` berarti guard meminjam dari `self`, jadi tidak
  boleh hidup lebih lama dari `BatasLogin` (bab [A10](A10-lifetime.md)).

**Periksa dan catat dalam satu kali mengunci.** Di `izinkan`:

- `entry(..).or_default()` mengambil `Vec` milik username itu, atau membuat `Vec`
  kosong jika belum ada.
- `retain` membuang waktu yang sudah lewat 15 menit.
- Percobaan dicatat **sebelum** password diperiksa. Jika login berhasil, handler
  memanggil `reset` yang menghapus catatan itu.

Mengapa tidak "periksa dulu, catat setelah password ternyata salah"? Karena
memeriksa password dengan argon2 butuh waktu. Jika 20 request datang bersamaan,
semuanya lolos pemeriksaan sebelum satu pun selesai dan tercatat gagal. Tes unit
`percobaan_bersamaan_tetap_dibatasi` membuktikan versi kita aman: dari 20 thread,
tepat 5 yang diizinkan.

Catatan disimpan di memori, bukan di database. Untuk satu server ini cukup.
Catatan hilang saat restart, dan itu tidak masalah.

**Ganti isi `src/services/mod.rs`:** tambahkan `pub mod batas_login;`.

<!-- beda: src/services/mod.rs tahap-6..tahap-7 -->
```diff
@@ -6,6 +6,7 @@
 use sqlx::PgPool;
 
 pub mod auth;
+pub mod batas_login;
 pub mod keranjang;
 pub mod laporan;
 pub mod pengaturan;
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/services/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/services/mod.rs dari tahap-7 -->
```rust
//! Logika bisnis dan query SQL.
//!
//! Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa
//! dites tanpa HTTP dan bisa dipakai ulang, misalnya untuk API JSON nanti.

use sqlx::PgPool;

pub mod auth;
pub mod batas_login;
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

**Ganti isi `src/state.rs`:** tambahkan `batas_login: Arc<BatasLogin>`.

<!-- beda: src/state.rs tahap-6..tahap-7 -->
```diff
@@ -5,17 +5,20 @@ use std::sync::Arc;
 use sqlx::PgPool;
 
 use crate::config::Config;
+use crate::services::batas_login::BatasLogin;
 
 /// Data yang dibagikan ke semua request.
 ///
 /// axum meng-clone state ini untuk setiap request, jadi isinya harus murah
-/// di-clone. `PgPool` sudah berisi `Arc` di dalamnya, sedangkan `Config`
-/// kita bungkus dengan `Arc` agar clone hanya menambah penghitung referensi,
-/// bukan menyalin seluruh isi konfigurasi.
+/// di-clone. `PgPool` sudah berisi `Arc` di dalamnya, sedangkan `Config` dan
+/// `BatasLogin` kita bungkus dengan `Arc` agar clone hanya menambah penghitung
+/// referensi. Untuk `BatasLogin` ini juga berarti semua request melihat dan
+/// mengubah catatan yang sama, bukan salinannya masing-masing.
 #[derive(Clone)]
 pub struct AppState {
     pub db: PgPool,
     pub config: Arc<Config>,
+    pub batas_login: Arc<BatasLogin>,
 }
 
 impl AppState {
@@ -23,6 +26,7 @@ impl AppState {
         AppState {
             db,
             config: Arc::new(config),
+            batas_login: Arc::new(BatasLogin::baru()),
         }
     }
 }
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/state.rs</code> setelah diubah</summary>

<!-- berkas: src/state.rs dari tahap-7 -->
```rust
//! State bersama yang bisa dipakai setiap handler.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;
use crate::services::batas_login::BatasLogin;

/// Data yang dibagikan ke semua request.
///
/// axum meng-clone state ini untuk setiap request, jadi isinya harus murah
/// di-clone. `PgPool` sudah berisi `Arc` di dalamnya, sedangkan `Config` dan
/// `BatasLogin` kita bungkus dengan `Arc` agar clone hanya menambah penghitung
/// referensi. Untuk `BatasLogin` ini juga berarti semua request melihat dan
/// mengubah catatan yang sama, bukan salinannya masing-masing.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub batas_login: Arc<BatasLogin>,
}

impl AppState {
    pub fn baru(db: PgPool, config: Config) -> AppState {
        AppState {
            db,
            config: Arc::new(config),
            batas_login: Arc::new(BatasLogin::baru()),
        }
    }
}
```
<!-- /berkas -->

</details>

axum meng-clone `AppState` untuk setiap request. Clone sebuah `Arc` tidak menyalin
isinya, hanya menambah penghitung. Semua clone menunjuk ke `BatasLogin` yang
sama. Tanpa `Arc`, setiap request akan punya catatan sendiri, dan pembatasnya
tidak berguna.

`AppState::baru` membuat `BatasLogin` sendiri, jadi pemanggilnya (`main.rs` dan
tes) tidak perlu diubah.

**Periksa:**

```bash
cargo test --lib
```

<!-- uji: cargo test --lib -->

Hasilnya `45 passed`: empat tes `BatasLogin`, termasuk tes 20 thread.

## Langkah 2 — Login yang dibatasi

**Ganti isi `src/routes/auth.rs`:**

<!-- beda: src/routes/auth.rs tahap-6..tahap-7 -->
```diff
@@ -13,6 +13,7 @@ use crate::auth::{cookie_hapus_sesi, cookie_sesi, token_dari_cookie};
 use crate::error::AppError;
 use crate::models::pengguna::PenggunaLogin;
 use crate::services;
+use crate::services::batas_login::PESAN_TERBLOKIR;
 use crate::state::AppState;
 use crate::views::{Layout, ParamPesan, render};
 
@@ -45,22 +46,38 @@ pub async fn proses_login(
     jar: CookieJar,
     Form(form): Form<LoginForm>,
 ) -> Result<Response, AppError> {
+    let sekarang = Utc::now();
+
+    // Username yang sudah 5 kali mencoba tanpa berhasil dalam 15 menit ditolak
+    // sebelum password diperiksa, termasuk jika kali ini password-nya benar.
+    if !state.batas_login.izinkan(&form.username, sekarang) {
+        tracing::warn!(username = %form.username.trim(), "login diblokir sementara");
+        let html = render(&HalamanLogin {
+            layout: Layout::tamu("Masuk"),
+            username: form.username,
+            error: Some(PESAN_TERBLOKIR.to_string()),
+        })?;
+        return Ok((StatusCode::TOO_MANY_REQUESTS, html).into_response());
+    }
+
     let hasil = services::auth::login(
         &state.db,
         &form.username,
         &form.password,
-        Utc::now(),
+        sekarang,
         state.config.lama_sesi_jam,
     )
     .await;
 
     match hasil {
         Ok(sesi) => {
+            state.batas_login.reset(&form.username);
             tracing::info!(username = %sesi.pengguna.username, "login berhasil");
             let jar = jar.add(cookie_sesi(sesi.token, state.config.cookie_secure));
             Ok((jar, Redirect::to("/")).into_response())
         }
         Err(AppError::Validasi(pesan)) => {
+            // Percobaan ini sudah tercatat oleh `izinkan` di atas.
             // Password tidak pernah ditulis ke log; username boleh.
             tracing::warn!(username = %form.username.trim(), "login gagal");
             let html = render(&HalamanLogin {
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/auth.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/auth.rs dari tahap-7 -->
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
use crate::services::batas_login::PESAN_TERBLOKIR;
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
    let sekarang = Utc::now();

    // Username yang sudah 5 kali mencoba tanpa berhasil dalam 15 menit ditolak
    // sebelum password diperiksa, termasuk jika kali ini password-nya benar.
    if !state.batas_login.izinkan(&form.username, sekarang) {
        tracing::warn!(username = %form.username.trim(), "login diblokir sementara");
        let html = render(&HalamanLogin {
            layout: Layout::tamu("Masuk"),
            username: form.username,
            error: Some(PESAN_TERBLOKIR.to_string()),
        })?;
        return Ok((StatusCode::TOO_MANY_REQUESTS, html).into_response());
    }

    let hasil = services::auth::login(
        &state.db,
        &form.username,
        &form.password,
        sekarang,
        state.config.lama_sesi_jam,
    )
    .await;

    match hasil {
        Ok(sesi) => {
            state.batas_login.reset(&form.username);
            tracing::info!(username = %sesi.pengguna.username, "login berhasil");
            let jar = jar.add(cookie_sesi(sesi.token, state.config.cookie_secure));
            Ok((jar, Redirect::to("/")).into_response())
        }
        Err(AppError::Validasi(pesan)) => {
            // Percobaan ini sudah tercatat oleh `izinkan` di atas.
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

</details>

- `izinkan` dipanggil sebelum password diperiksa. Jika ditolak, halaman login
  dirender ulang dengan status `429 Too Many Requests`.
- `Utc::now()` dipanggil sekali dan disimpan di `sekarang`, lalu dipakai untuk
  pembatas maupun sesi. Semua bagian satu request melihat waktu yang sama.
- `LoginForm` tidak lagi menurunkan `Debug`, karena berisi password. Dengan
  begitu struct ini tidak bisa tak sengaja tercetak ke log lewat `{:?}`.

**Ganti isi `src/routes/pengguna.rs`:** alasan yang sama, hapus `Debug` dari form
yang berisi password.

<!-- beda: src/routes/pengguna.rs tahap-6..tahap-7 -->
```diff
@@ -66,7 +66,10 @@ pub async fn daftar(
 }
 
 /// Isian form tambah pengguna, apa adanya dari browser.
-#[derive(Debug, Default, Deserialize)]
+///
+/// Tanpa `Debug`, karena berisi password: dengan begitu struct ini tidak bisa
+/// tak sengaja tercetak ke log lewat `{:?}`.
+#[derive(Default, Deserialize)]
 pub struct PenggunaForm {
     username: String,
     nama: String,
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/pengguna.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/pengguna.rs dari tahap-7 -->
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
///
/// Tanpa `Debug`, karena berisi password: dengan begitu struct ini tidak bisa
/// tak sengaja tercetak ke log lewat `{:?}`.
#[derive(Default, Deserialize)]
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

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

## Langkah 3 — Halaman ramah untuk error yang tidak lewat `AppError`

Sejak Tahap 1, error dari handler (`AppError`) sudah menjadi halaman ramah.
Tetapi ada error yang dibuat **sebelum** handler berjalan:

- extractor `Path<i64>` menolak `/transaksi/abc` (400),
- metode salah, misalnya POST ke `/dasbor` (405),
- body terlalu besar (413) dan timeout,
- file statis yang tidak ada (404 dari `ServeDir`).

Respons seperti itu berupa teks Inggris atau kosong.

**Ganti isi `src/error.rs`:**

<!-- beda: src/error.rs tahap-6..tahap-7 -->
```diff
@@ -131,12 +131,87 @@ pub async fn tampilkan_error(request: Request, next: Next) -> Response {
     let htmx = views::adalah_htmx(request.headers());
     let respons = next.run(request).await;
 
-    match respons.extensions().get::<ErrorTertunda>().cloned() {
-        Some(error) => respons_error(error, htmx),
+    if let Some(error) = respons.extensions().get::<ErrorTertunda>().cloned() {
+        return respons_error(error, htmx);
+    }
+    match penolakan_luar(&respons) {
+        Some(pesan) => respons_penolakan(respons.status(), pesan, htmx),
         None => respons,
     }
 }
 
+/// Status yang dipakai `TimeoutLayer` saat request melewati 30 detik.
+///
+/// Sengaja bukan 408: Chrome mengirim ulang request (termasuk POST) yang dibalas
+/// 408 di koneksi keep-alive, padahal di sini handler-nya yang lambat.
+pub const STATUS_TIMEOUT: StatusCode = StatusCode::SERVICE_UNAVAILABLE;
+
+/// Mengenali error yang tidak berasal dari `AppError`: penolakan extractor axum
+/// (misalnya form yang tidak bisa dibaca), batas ukuran body, timeout, metode
+/// yang salah, dan file statis yang tidak ada. Respons seperti itu berupa teks
+/// polos berbahasa Inggris atau kosong; di sini diberi pesan yang ramah.
+///
+/// Respons HTML dibiarkan, misalnya halaman login gagal dengan status 422.
+fn penolakan_luar(respons: &Response) -> Option<&'static str> {
+    let content_type = respons
+        .headers()
+        .get(header::CONTENT_TYPE)
+        .and_then(|nilai| nilai.to_str().ok());
+    if content_type.is_some_and(|ct| ct.starts_with("text/html")) {
+        return None;
+    }
+    match respons.status() {
+        StatusCode::BAD_REQUEST
+        | StatusCode::UNPROCESSABLE_ENTITY
+        | StatusCode::UNSUPPORTED_MEDIA_TYPE => Some("Data yang dikirim tidak valid."),
+        StatusCode::NOT_FOUND => Some("Halaman atau data yang dicari tidak ditemukan."),
+        StatusCode::METHOD_NOT_ALLOWED => Some("Alamat ini tidak menerima permintaan seperti itu."),
+        StatusCode::PAYLOAD_TOO_LARGE => Some("Data yang dikirim terlalu besar."),
+        // Respons timeout tidak punya body maupun Content-Type. `/health` yang
+        // membalas 503 membawa teks, jadi tidak ikut diubah.
+        STATUS_TIMEOUT if content_type.is_none() => {
+            Some("Permintaan terlalu lama diproses. Silakan coba lagi.")
+        }
+        _ => None,
+    }
+}
+
+fn respons_penolakan(status: StatusCode, pesan: &str, htmx: bool) -> Response {
+    if htmx {
+        return teks_untuk_htmx(status, pesan.to_string());
+    }
+    let judul = match status {
+        StatusCode::NOT_FOUND => "Tidak ditemukan",
+        STATUS_TIMEOUT => "Terjadi kesalahan",
+        _ => "Permintaan tidak bisa diproses",
+    };
+    halaman_error(status, judul, pesan.to_string())
+}
+
+/// Respons teks polos untuk request htmx yang gagal; `app.js` menampilkannya
+/// sebagai notifikasi lewat event `htmx:responseError`.
+fn teks_untuk_htmx(status: StatusCode, pesan: String) -> Response {
+    let mut respons = (status, pesan).into_response();
+    respons.headers_mut().insert(
+        header::CONTENT_TYPE,
+        HeaderValue::from_static("text/plain; charset=utf-8"),
+    );
+    respons
+}
+
+/// Halaman error ramah berbasis `base.html`.
+fn halaman_error(status: StatusCode, judul: &str, pesan: String) -> Response {
+    let halaman = HalamanError {
+        layout: Layout::tamu(judul),
+        kode: status.as_u16(),
+        pesan,
+    };
+    match halaman.render() {
+        Ok(html) => (status, Html(html)).into_response(),
+        Err(_) => (status, halaman.pesan).into_response(),
+    }
+}
+
 fn respons_error(error: ErrorTertunda, htmx: bool) -> Response {
     match (error.jenis, htmx) {
         (JenisError::BelumLogin, false) => Redirect::to("/login").into_response(),
@@ -163,32 +238,15 @@ fn respons_error(error: ErrorTertunda, htmx: bool) -> Response {
             headers.insert("HX-Reswap", HeaderValue::from_static("innerHTML"));
             respons
         }
-        (jenis, true) => {
-            // Teks biasa; app.js menampilkannya sebagai notifikasi.
-            let mut respons = (status_untuk(jenis), error.pesan).into_response();
-            respons.headers_mut().insert(
-                header::CONTENT_TYPE,
-                HeaderValue::from_static("text/plain; charset=utf-8"),
-            );
-            respons
-        }
+        (jenis, true) => teks_untuk_htmx(status_untuk(jenis), error.pesan),
         (jenis, false) => {
-            let status = status_untuk(jenis);
             let judul = match jenis {
                 JenisError::Terlarang => "Akses ditolak",
                 JenisError::TidakDitemukan => "Tidak ditemukan",
                 JenisError::Validasi => "Permintaan tidak bisa diproses",
                 _ => "Terjadi kesalahan",
             };
-            let halaman = HalamanError {
-                layout: Layout::tamu(judul),
-                kode: status.as_u16(),
-                pesan: error.pesan.clone(),
-            };
-            match halaman.render() {
-                Ok(html) => (status, Html(html)).into_response(),
-                Err(_) => (status, error.pesan).into_response(),
-            }
+            halaman_error(status_untuk(jenis), judul, error.pesan)
         }
     }
 }
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/error.rs</code> setelah diubah</summary>

<!-- berkas: src/error.rs dari tahap-7 -->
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

    if let Some(error) = respons.extensions().get::<ErrorTertunda>().cloned() {
        return respons_error(error, htmx);
    }
    match penolakan_luar(&respons) {
        Some(pesan) => respons_penolakan(respons.status(), pesan, htmx),
        None => respons,
    }
}

/// Status yang dipakai `TimeoutLayer` saat request melewati 30 detik.
///
/// Sengaja bukan 408: Chrome mengirim ulang request (termasuk POST) yang dibalas
/// 408 di koneksi keep-alive, padahal di sini handler-nya yang lambat.
pub const STATUS_TIMEOUT: StatusCode = StatusCode::SERVICE_UNAVAILABLE;

/// Mengenali error yang tidak berasal dari `AppError`: penolakan extractor axum
/// (misalnya form yang tidak bisa dibaca), batas ukuran body, timeout, metode
/// yang salah, dan file statis yang tidak ada. Respons seperti itu berupa teks
/// polos berbahasa Inggris atau kosong; di sini diberi pesan yang ramah.
///
/// Respons HTML dibiarkan, misalnya halaman login gagal dengan status 422.
fn penolakan_luar(respons: &Response) -> Option<&'static str> {
    let content_type = respons
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|nilai| nilai.to_str().ok());
    if content_type.is_some_and(|ct| ct.starts_with("text/html")) {
        return None;
    }
    match respons.status() {
        StatusCode::BAD_REQUEST
        | StatusCode::UNPROCESSABLE_ENTITY
        | StatusCode::UNSUPPORTED_MEDIA_TYPE => Some("Data yang dikirim tidak valid."),
        StatusCode::NOT_FOUND => Some("Halaman atau data yang dicari tidak ditemukan."),
        StatusCode::METHOD_NOT_ALLOWED => Some("Alamat ini tidak menerima permintaan seperti itu."),
        StatusCode::PAYLOAD_TOO_LARGE => Some("Data yang dikirim terlalu besar."),
        // Respons timeout tidak punya body maupun Content-Type. `/health` yang
        // membalas 503 membawa teks, jadi tidak ikut diubah.
        STATUS_TIMEOUT if content_type.is_none() => {
            Some("Permintaan terlalu lama diproses. Silakan coba lagi.")
        }
        _ => None,
    }
}

fn respons_penolakan(status: StatusCode, pesan: &str, htmx: bool) -> Response {
    if htmx {
        return teks_untuk_htmx(status, pesan.to_string());
    }
    let judul = match status {
        StatusCode::NOT_FOUND => "Tidak ditemukan",
        STATUS_TIMEOUT => "Terjadi kesalahan",
        _ => "Permintaan tidak bisa diproses",
    };
    halaman_error(status, judul, pesan.to_string())
}

/// Respons teks polos untuk request htmx yang gagal; `app.js` menampilkannya
/// sebagai notifikasi lewat event `htmx:responseError`.
fn teks_untuk_htmx(status: StatusCode, pesan: String) -> Response {
    let mut respons = (status, pesan).into_response();
    respons.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    respons
}

/// Halaman error ramah berbasis `base.html`.
fn halaman_error(status: StatusCode, judul: &str, pesan: String) -> Response {
    let halaman = HalamanError {
        layout: Layout::tamu(judul),
        kode: status.as_u16(),
        pesan,
    };
    match halaman.render() {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => (status, halaman.pesan).into_response(),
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
        (jenis, true) => teks_untuk_htmx(status_untuk(jenis), error.pesan),
        (jenis, false) => {
            let judul = match jenis {
                JenisError::Terlarang => "Akses ditolak",
                JenisError::TidakDitemukan => "Tidak ditemukan",
                JenisError::Validasi => "Permintaan tidak bisa diproses",
                _ => "Terjadi kesalahan",
            };
            halaman_error(status_untuk(jenis), judul, error.pesan)
        }
    }
}

/// Handler untuk rute yang tidak terdaftar.
pub async fn tidak_ditemukan() -> AppError {
    AppError::TidakDitemukan
}
```
<!-- /berkas -->

</details>

Middleware `tampilkan_error` kini juga memeriksa respons yang tidak membawa
titipan `ErrorTertunda`, lewat fungsi `penolakan_luar`:

- Respons HTML dibiarkan. Halaman login gagal (HTML, status 422) tidak ikut
  diubah.
- Cabang `STATUS_TIMEOUT if content_type.is_none()` adalah *match guard*: cocok
  hanya jika statusnya 503 **dan** respons tidak punya `Content-Type`. `/health`
  yang membalas 503 membawa teks, jadi tidak ikut diubah.
- Konstanta seperti `STATUS_TIMEOUT` bisa dipakai sebagai pola `match`.

**Mengapa timeout memakai status 503, bukan 408 *Request Timeout*?** 408 berarti
"klien terlalu lama mengirim request". Chrome yang menerima 408 di koneksi
keep-alive mengirim ulang request itu, termasuk POST. Di sini yang lambat adalah
handler, jadi 503 lebih jujur dan tidak memicu pengiriman ulang.

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

## Langkah 4 — Lapisan middleware: header keamanan, batas body, dan timeout

Di tower, *Service* adalah sesuatu yang menerima request dan mengembalikan
respons. Handler axum adalah service. *Layer* adalah pembungkus: ia menerima
service lalu mengembalikan service baru yang mengerjakan sesuatu sebelum atau
sesudah service di dalamnya. Pembungkusnya bisa ditumpuk seperti bawang.

**Ganti isi `src/routes/mod.rs`:**

<!-- beda: src/routes/mod.rs tahap-6..tahap-7 -->
```diff
@@ -3,10 +3,16 @@
 //! Lapisan `routes` membaca input, memeriksa hak akses, memanggil service, lalu
 //! merender template. Lapisan ini tidak menulis SQL.
 
+use std::time::Duration;
+
 use axum::Router;
+use axum::http::{HeaderValue, header};
 use axum::middleware;
 use axum::routing::{get, post};
+use tower_http::limit::RequestBodyLimitLayer;
 use tower_http::services::ServeDir;
+use tower_http::set_header::SetResponseHeaderLayer;
+use tower_http::timeout::TimeoutLayer;
 use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
 use tracing::Level;
 
@@ -40,6 +46,20 @@ impl AktifForm {
     }
 }
 
+/// Ukuran body request paling besar. Form terbesar di aplikasi ini jauh di bawahnya.
+pub const MAKS_BODY: usize = 64 * 1024;
+
+/// Lama maksimal satu request diproses sebelum dihentikan.
+pub const BATAS_WAKTU: Duration = Duration::from_secs(30);
+
+/// Content-Security-Policy: browser hanya memuat skrip, gaya, dan gambar dari
+/// server ini sendiri. Skrip inline ditolak, jadi XSS yang lolos pun tidak bisa
+/// menjalankan JavaScript. `'unsafe-inline'` hanya untuk gaya (atribut `style`
+/// lebar batang grafik dan gaya indikator bawaan htmx).
+pub const CSP: &str = "default-src 'self'; script-src 'self'; \
+style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
+frame-ancestors 'none'; form-action 'self'";
+
 /// Menyusun seluruh rute beserta middleware-nya.
 pub fn router(state: AppState) -> Router {
     let file_statis = ServeDir::new(&state.config.static_dir);
@@ -50,7 +70,7 @@ pub fn router(state: AppState) -> Router {
         .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
         .on_response(DefaultOnResponse::new().level(Level::INFO));
 
-    Router::new()
+    let router = Router::new()
         // Tahap 1
         .route("/health", get(beranda::health))
         .nest_service("/static", file_statis)
@@ -110,14 +130,41 @@ pub fn router(state: AppState) -> Router {
         .route("/transaksi/{id}/batal", post(transaksi::batal))
         .route("/laporan/penjualan", get(laporan::penjualan))
         .route("/laporan/penjualan.csv", get(laporan::penjualan_csv))
-        .fallback(error::tidak_ditemukan)
-        // Layer yang ditambahkan belakangan membungkus layer sebelumnya.
-        // Urutan dari dalam ke luar: cek Origin → penampil error → trace.
+        .fallback(error::tidak_ditemukan);
+
+    // Setiap `.layer(...)` membungkus semua yang sudah ada sebelumnya, jadi layer
+    // terakhir adalah yang paling luar. Urutan dari dalam ke luar:
+    //
+    // 1. cek Origin          menolak POST dari situs lain
+    // 2. batas body 64 KB    menolak request yang terlalu besar (413)
+    // 3. timeout 30 detik    menghentikan handler yang terlalu lama (503)
+    // 4. penampil error      mengubah error dari 1–3 dan dari handler menjadi
+    //                        halaman ramah atau partial htmx
+    // 5. header keamanan     ikut terpasang di halaman error
+    // 6. trace               mencatat semuanya, termasuk durasi total
+    router
         .layer(middleware::from_fn_with_state(
             state.clone(),
             autentikasi::cek_origin,
         ))
+        .layer(RequestBodyLimitLayer::new(MAKS_BODY))
+        .layer(TimeoutLayer::with_status_code(
+            error::STATUS_TIMEOUT,
+            BATAS_WAKTU,
+        ))
         .layer(middleware::from_fn(error::tampilkan_error))
+        .layer(SetResponseHeaderLayer::overriding(
+            header::CONTENT_SECURITY_POLICY,
+            HeaderValue::from_static(CSP),
+        ))
+        .layer(SetResponseHeaderLayer::overriding(
+            header::X_CONTENT_TYPE_OPTIONS,
+            HeaderValue::from_static("nosniff"),
+        ))
+        .layer(SetResponseHeaderLayer::overriding(
+            header::REFERRER_POLICY,
+            HeaderValue::from_static("same-origin"),
+        ))
         .layer(trace)
         .with_state(state)
 }
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/routes/mod.rs</code> setelah diubah</summary>

<!-- berkas: src/routes/mod.rs dari tahap-7 -->
```rust
//! Daftar rute aplikasi dan middleware yang membungkusnya.
//!
//! Lapisan `routes` membaca input, memeriksa hak akses, memanggil service, lalu
//! merender template. Lapisan ini tidak menulis SQL.

use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, header};
use axum::middleware;
use axum::routing::{get, post};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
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

/// Ukuran body request paling besar. Form terbesar di aplikasi ini jauh di bawahnya.
pub const MAKS_BODY: usize = 64 * 1024;

/// Lama maksimal satu request diproses sebelum dihentikan.
pub const BATAS_WAKTU: Duration = Duration::from_secs(30);

/// Content-Security-Policy: browser hanya memuat skrip, gaya, dan gambar dari
/// server ini sendiri. Skrip inline ditolak, jadi XSS yang lolos pun tidak bisa
/// menjalankan JavaScript. `'unsafe-inline'` hanya untuk gaya (atribut `style`
/// lebar batang grafik dan gaya indikator bawaan htmx).
pub const CSP: &str = "default-src 'self'; script-src 'self'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
frame-ancestors 'none'; form-action 'self'";

/// Menyusun seluruh rute beserta middleware-nya.
pub fn router(state: AppState) -> Router {
    let file_statis = ServeDir::new(&state.config.static_dir);

    // Mencatat setiap request (metode, path, status, durasi) di level INFO.
    // Header tidak ikut dicatat, sehingga cookie sesi tidak masuk log.
    let trace = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    let router = Router::new()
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
        .fallback(error::tidak_ditemukan);

    // Setiap `.layer(...)` membungkus semua yang sudah ada sebelumnya, jadi layer
    // terakhir adalah yang paling luar. Urutan dari dalam ke luar:
    //
    // 1. cek Origin          menolak POST dari situs lain
    // 2. batas body 64 KB    menolak request yang terlalu besar (413)
    // 3. timeout 30 detik    menghentikan handler yang terlalu lama (503)
    // 4. penampil error      mengubah error dari 1–3 dan dari handler menjadi
    //                        halaman ramah atau partial htmx
    // 5. header keamanan     ikut terpasang di halaman error
    // 6. trace               mencatat semuanya, termasuk durasi total
    router
        .layer(middleware::from_fn_with_state(
            state.clone(),
            autentikasi::cek_origin,
        ))
        .layer(RequestBodyLimitLayer::new(MAKS_BODY))
        .layer(TimeoutLayer::with_status_code(
            error::STATUS_TIMEOUT,
            BATAS_WAKTU,
        ))
        .layer(middleware::from_fn(error::tampilkan_error))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
        .layer(trace)
        .with_state(state)
}
```
<!-- /berkas -->

</details>

Daftar rute kini dibuat dulu di variabel `router`, lalu dibungkus layer. Komentar
di atas `.layer(...)` pertama menjelaskan urutannya dari dalam ke luar. Dua hal
yang paling penting:

- Header keamanan berada **di luar** penampil error, sehingga halaman error juga
  mendapat header itu.
- Batas body dan timeout berada **di dalam** penampil error, sehingga 413 dan
  timeout yang mereka buat bisa diubah menjadi halaman ramah.

`RequestBodyLimitLayer`, `TimeoutLayer`, dan `SetResponseHeaderLayer` datang dari
crate `tower-http`. Kita tidak menulis layer sendiri; cukup menyusunnya.

**Content-Security-Policy (CSP)** memberi tahu browser dari mana saja halaman
boleh memuat sesuatu:

```rust
// src/routes/mod.rs
pub const CSP: &str = "default-src 'self'; script-src 'self'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
frame-ancestors 'none'; form-action 'self'";
```

- `script-src 'self'`: hanya file JavaScript dari server ini. Skrip inline,
  misalnya `<script>...</script>` atau `onclick="..."`, ditolak browser. Jika ada
  celah XSS yang lolos dari escaping Askama, skrip sisipan penyerang tetap tidak
  jalan.
- `style-src 'unsafe-inline'`: atribut `style` diizinkan, karena batang grafik
  dasbor memakai `style="width: 40%"`.
- `frame-ancestors 'none'`: halaman tidak boleh dimuat di dalam `<iframe>` situs
  lain (melindungi dari *clickjacking*).
- `form-action 'self'`: form hanya boleh dikirim ke server ini.

Inilah alasan aturan "tanpa JavaScript inline" sejak Tahap 1. Seandainya ada satu
`onclick` di template, CSP ini akan merusak tombol itu. Backslash di akhir baris
adalah *line continuation* string Rust: baris baru dan spasi di awal baris
berikutnya dibuang, jadi hasilnya satu baris panjang.

**Batas ukuran dan waktu:**

- `MAKS_BODY` (64 KB): tanpa batas, orang bisa mengirim form 1 GB dan
  menghabiskan memori server. `RequestBodyLimitLayer` langsung menolak request
  dengan `Content-Length` di atas batas.
- `BATAS_WAKTU` (30 detik): `TimeoutLayer` menghentikan handler yang berjalan
  terlalu lama. Future handler di-*drop*; transaksi database yang belum
  di-commit otomatis di-rollback oleh sqlx.

**Periksa:**

```bash
cargo check
```

<!-- uji: cargo check -->

## Langkah 5 — Tugas latar membersihkan catatan login

**Ganti isi `src/main.rs`:**

<!-- beda: src/main.rs tahap-6..tahap-7 -->
```diff
@@ -5,7 +5,6 @@ use std::time::Duration;
 
 use anyhow::Context;
 use chrono::Utc;
-use sqlx::PgPool;
 use sqlx::postgres::PgPoolOptions;
 use tokio::net::TcpListener;
 use tracing_subscriber::EnvFilter;
@@ -61,11 +60,12 @@ async fn main() -> anyhow::Result<()> {
         );
     }
 
-    // Tugas latar: bersihkan sesi kedaluwarsa setiap jam.
-    tokio::spawn(bersihkan_sesi_berkala(db.clone()));
-
     let alamat = config.alamat_server;
     let state = AppState::baru(db, config);
+
+    // Tugas latar: bersihkan sesi kedaluwarsa dan catatan login gagal setiap jam.
+    tokio::spawn(bersihkan_berkala(state.clone()));
+
     let app = buat_app(state);
 
     let listener = TcpListener::bind(alamat)
@@ -82,20 +82,25 @@ async fn main() -> anyhow::Result<()> {
     Ok(())
 }
 
-/// Menghapus sesi kedaluwarsa setiap jam, selama server berjalan.
+/// Setiap jam, selama server berjalan: menghapus sesi kedaluwarsa dan
+/// catatan login gagal yang sudah lewat 15 menit.
 ///
 /// `tokio::spawn` menjalankan fungsi ini sebagai tugas terpisah. Karena tugas
 /// itu bisa hidup lebih lama dari `main`, ia harus memiliki datanya sendiri:
-/// itulah sebabnya pool di-clone lalu dipindahkan (`move`) ke sini.
-async fn bersihkan_sesi_berkala(db: PgPool) {
+/// itulah sebabnya state di-clone lalu dipindahkan (`move`) ke sini. Clone
+/// `AppState` murah, dan `batas_login` di dalamnya menunjuk ke objek yang sama
+/// dengan yang dipakai handler login, karena dibungkus `Arc`.
+async fn bersihkan_berkala(state: AppState) {
     let mut jeda = tokio::time::interval(Duration::from_secs(60 * 60));
     loop {
         jeda.tick().await;
-        match services::auth::bersihkan_sesi_kedaluwarsa(&db, Utc::now()).await {
+        let sekarang = Utc::now();
+        match services::auth::bersihkan_sesi_kedaluwarsa(&state.db, sekarang).await {
             Ok(0) => {}
             Ok(jumlah) => tracing::info!(jumlah, "sesi kedaluwarsa dibersihkan"),
             Err(error) => tracing::warn!(%error, "gagal membersihkan sesi kedaluwarsa"),
         }
+        state.batas_login.bersihkan(sekarang);
     }
 }
 
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/main.rs</code> setelah diubah</summary>

<!-- berkas: src/main.rs dari tahap-7 -->
```rust
//! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
//! menjalankan migrasi, lalu menjalankan server sampai dihentikan.

use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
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

    let alamat = config.alamat_server;
    let state = AppState::baru(db, config);

    // Tugas latar: bersihkan sesi kedaluwarsa dan catatan login gagal setiap jam.
    tokio::spawn(bersihkan_berkala(state.clone()));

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

/// Setiap jam, selama server berjalan: menghapus sesi kedaluwarsa dan
/// catatan login gagal yang sudah lewat 15 menit.
///
/// `tokio::spawn` menjalankan fungsi ini sebagai tugas terpisah. Karena tugas
/// itu bisa hidup lebih lama dari `main`, ia harus memiliki datanya sendiri:
/// itulah sebabnya state di-clone lalu dipindahkan (`move`) ke sini. Clone
/// `AppState` murah, dan `batas_login` di dalamnya menunjuk ke objek yang sama
/// dengan yang dipakai handler login, karena dibungkus `Arc`.
async fn bersihkan_berkala(state: AppState) {
    let mut jeda = tokio::time::interval(Duration::from_secs(60 * 60));
    loop {
        jeda.tick().await;
        let sekarang = Utc::now();
        match services::auth::bersihkan_sesi_kedaluwarsa(&state.db, sekarang).await {
            Ok(0) => {}
            Ok(jumlah) => tracing::info!(jumlah, "sesi kedaluwarsa dibersihkan"),
            Err(error) => tracing::warn!(%error, "gagal membersihkan sesi kedaluwarsa"),
        }
        state.batas_login.bersihkan(sekarang);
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

Tugas latar kini menerima seluruh `AppState` (bukan hanya pool), supaya bisa
membersihkan sesi kedaluwarsa dan catatan login gagal sekaligus. Clone
`AppState` murah, dan `batas_login` di dalamnya menunjuk ke objek yang sama
dengan yang dipakai handler login, karena dibungkus `Arc`.

**Periksa:**

```bash
cargo run
```

<!-- uji: cargo build -->

Dari terminal lain:

```bash
curl -I http://localhost:3000/login
```

Keluarannya memuat `content-security-policy`, `x-content-type-options`, dan
`referrer-policy`. Lalu di browser:

1. Login dengan password salah 5 kali. Percobaan ke-6 ditolak, walaupun
   password-nya benar.
2. Buka `/transaksi/abc` dan `/static/tidak-ada.css`: halaman error berbahasa
   Indonesia.

Restart server untuk menghapus catatan login gagal, lalu login seperti biasa.

## Langkah 6 — Tes keamanan dan matriks hak akses

**Buat `tests/keamanan.rs`:**

<!-- berkas: tests/keamanan.rs dari tahap-7 -->
```rust
//! Tes Tahap 7: header keamanan, pembatas login, batas body, dan halaman error.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::routes::{CSP, MAKS_BODY};
use sqlx::PgPool;

fn cek_header_keamanan(respons: &Respons, konteks: &str) {
    assert_eq!(
        respons.header("content-security-policy"),
        Some(CSP),
        "{konteks}"
    );
    assert_eq!(
        respons.header("x-content-type-options"),
        Some("nosniff"),
        "{konteks}"
    );
    assert_eq!(
        respons.header("referrer-policy"),
        Some("same-origin"),
        "{konteks}"
    );
}

#[test]
fn csp_sesuai_dokumen() {
    assert_eq!(
        CSP,
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; frame-ancestors 'none'; form-action 'self'"
    );
}

#[sqlx::test]
async fn header_keamanan_di_semua_jenis_respons(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let head = Request::builder()
        .method("HEAD")
        .uri("/login")
        .body(Body::empty())
        .unwrap();
    let kasus = [
        ("HEAD /login", kirim(&app, head).await),
        ("halaman login", kirim(&app, get("/login")).await),
        ("file statis", kirim(&app, get("/static/app.js")).await),
        ("redirect tamu", kirim(&app, get("/kasir")).await),
        ("404", kirim(&app, get("/tidak-ada")).await),
        (
            "403",
            kirim(&app, get_dengan("/dasbor", &cookie_kasir)).await,
        ),
        ("health", kirim(&app, get("/health")).await),
    ];
    for (konteks, respons) in &kasus {
        cek_header_keamanan(respons, konteks);
    }
}

#[sqlx::test]
async fn login_diblokir_setelah_lima_kali_gagal(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    buat_pengguna(&db, "kasir2", Peran::Kasir).await;

    for _ in 0..5 {
        let respons = kirim(
            &app,
            post_form("/login", "username=kasir1&password=salah", None),
        )
        .await;
        assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(respons.body.contains("Username atau password salah"));
    }

    // Percobaan ke-6 ditolak, walaupun password-nya benar, dan huruf besar
    // atau spasi pada username tidak mengelabui pembatas.
    let body = format!("username=+Kasir1+&password={PASSWORD_TES}");
    let respons = kirim(&app, post_form("/login", &body, None)).await;
    assert_eq!(respons.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(
        respons
            .body
            .contains("Terlalu banyak percobaan, coba lagi nanti")
    );
    assert!(respons.header("set-cookie").is_none());

    // Username lain tidak ikut terblokir.
    login(&app, "kasir2").await;
}

#[sqlx::test]
async fn login_berhasil_mereset_hitungan_gagal(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    for _ in 0..4 {
        kirim(
            &app,
            post_form("/login", "username=kasir1&password=salah", None),
        )
        .await;
    }
    login(&app, "kasir1").await;
    for _ in 0..4 {
        kirim(
            &app,
            post_form("/login", "username=kasir1&password=salah", None),
        )
        .await;
    }
    // Tanpa reset, ini percobaan ke-9 dan akan ditolak.
    login(&app, "kasir1").await;
}

#[sqlx::test]
async fn body_terlalu_besar_ditolak(db: PgPool) {
    let app = app_tes(db.clone());
    let besar = format!("username=a&password={}", "x".repeat(MAKS_BODY));

    // Dengan header Content-Length: ditolak sebelum body dibaca.
    let request = Request::builder()
        .method("POST")
        .uri("/login")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("content-length", besar.len())
        .body(Body::from(besar.clone()))
        .unwrap();
    let respons = kirim(&app, request).await;
    assert_eq!(respons.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(respons.body.contains("Data yang dikirim terlalu besar"));
    assert!(
        respons
            .header("content-type")
            .unwrap()
            .starts_with("text/html")
    );

    // Tanpa Content-Length: body dihentikan saat dibaca melewati batas.
    let respons = kirim(&app, post_form("/login", &besar, None)).await;
    assert_eq!(respons.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(respons.body.contains("Data yang dikirim terlalu besar"));

    // Body normal tetap diterima.
    let respons = kirim(&app, post_form("/login", "username=a&password=b", None)).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn penolakan_di_luar_handler_tampil_ramah(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    // Path yang bukan angka: penolakan extractor `Path`, biasanya teks Inggris.
    let respons = kirim(&app, get_dengan("/transaksi/abc", &cookie)).await;
    assert_eq!(respons.status, StatusCode::BAD_REQUEST);
    assert!(respons.body.contains("Data yang dikirim tidak valid"));
    assert!(respons.body.contains("Kembali ke beranda"));

    // Metode yang salah.
    let respons = kirim(&app, post_form("/dasbor", "", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(
        respons
            .body
            .contains("tidak menerima permintaan seperti itu")
    );

    // File statis yang tidak ada.
    let respons = kirim(&app, get("/static/tidak-ada.css")).await;
    assert_eq!(respons.status, StatusCode::NOT_FOUND);
    assert!(respons.body.contains("tidak ditemukan"));

    // Untuk htmx, pesannya teks polos agar app.js bisa menampilkannya.
    let respons = kirim(&app, htmx(get_dengan("/transaksi/abc", &cookie))).await;
    assert_eq!(respons.status, StatusCode::BAD_REQUEST);
    assert_eq!(respons.body, "Data yang dikirim tidak valid.");

    // Halaman login gagal (HTML 422) tidak ikut diubah.
    let respons = kirim(&app, post_form("/login", "username=x&password=y", None)).await;
    assert!(respons.body.contains("Username atau password salah"));
}

#[sqlx::test]
async fn halaman_error_ramah_tanpa_detail_teknis(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/dasbor", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
    assert!(respons.body.contains("Akses ditolak"));
    assert!(respons.body.contains("<html"));

    let respons = kirim(&app, get_dengan("/produk/999999/ubah", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    let respons = kirim(&app, get_dengan("/transaksi/999999", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::NOT_FOUND);
    assert!(respons.body.contains("Tidak ditemukan"));
}
```
<!-- /berkas -->

Tes `header_keamanan_di_semua_jenis_respons` memeriksa header keamanan di halaman
biasa, file statis, redirect, dan halaman error. Tes lain memeriksa pembatas
login lewat HTTP, batas body, dan halaman ramah untuk 400, 404, dan 405.

**Buat `tests/akses.rs`:**

<!-- berkas: tests/akses.rs dari tahap-7 -->
```rust
//! Tes Tahap 7: matriks hak akses.
//!
//! Setiap rute di bagian 9 dokumen perancangan dicoba sebagai tamu, kasir, dan
//! pemilik. Ini tes berbasis tabel: datanya satu daftar `Rute`, dan satu
//! perulangan memeriksa semuanya. Menambah rute baru cukup dengan menambah satu
//! baris di `daftar_rute`.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use common::*;
use kasir_umkm::auth::NAMA_COOKIE_SESI;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services;
use sqlx::PgPool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Akses {
    Publik,
    /// Pemilik dan kasir.
    Semua,
    Pemilik,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sebagai {
    Tamu,
    Kasir,
    Pemilik,
}

/// Hasil yang dilihat dari luar.
#[derive(Debug, PartialEq, Eq)]
enum Hasil {
    /// 303 ke `/login` tanpa Set-Cookie: extractor menolak karena belum login.
    KeLogin,
    /// 403: login, tetapi perannya tidak boleh.
    Ditolak,
    /// Handler benar-benar berjalan (berhasil atau gagal validasi).
    Diizinkan,
}

struct Rute {
    metode: &'static str,
    path: String,
    body: String,
    akses: Akses,
}

fn get_(path: impl Into<String>, akses: Akses) -> Rute {
    Rute {
        metode: "GET",
        path: path.into(),
        body: String::new(),
        akses,
    }
}

fn post_(path: impl Into<String>, body: impl Into<String>, akses: Akses) -> Rute {
    Rute {
        metode: "POST",
        path: path.into(),
        body: body.into(),
        akses,
    }
}

/// Id data contoh yang dipakai di path.
struct Data {
    kasir: i64,
    pemilik: i64,
    pengguna_lain: i64,
    produk: i64,
    kategori: i64,
    /// Transaksi milik `kasir`, sehingga kasir boleh membukanya.
    transaksi: i64,
}

async fn siapkan(db: &PgPool) -> Data {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let pengguna_lain = buat_pengguna(db, "kasir2", Peran::Kasir).await;
    let kategori = services::produk::buat_kategori(db, "Minuman")
        .await
        .unwrap();
    let produk = buat_produk(db, "Teh botol", 5_000, 100, pemilik).await;
    let transaksi =
        buat_transaksi(db, kasir, &[(produk, 1)], bayar_tunai(5_000), waktu_tes()).await;
    Data {
        kasir,
        pemilik,
        pengguna_lain,
        produk,
        kategori,
        transaksi,
    }
}

/// Semua rute bagian 9, berurutan menurut tahap. Rute yang mengubah data
/// diletakkan setelah rute yang masih memerlukan data itu.
fn daftar_rute(d: &Data) -> Vec<Rute> {
    use Akses::*;
    let p = d.produk;
    let k = d.kategori;
    let u = d.pengguna_lain;
    let t = d.transaksi;
    vec![
        // Tahap 1
        get_("/health", Publik),
        get_("/static/app.css", Publik),
        // Tahap 2
        get_("/login", Publik),
        post_("/login", "username=tidakada&password=salah", Publik),
        get_("/", Semua),
        get_("/akun/password", Semua),
        post_("/akun/password", "", Semua),
        get_("/pengguna", Pemilik),
        get_("/pengguna/baru", Pemilik),
        post_("/pengguna", "", Pemilik),
        post_(format!("/pengguna/{u}/aktif"), "aktif=true", Pemilik),
        post_(format!("/pengguna/{u}/reset-password"), "", Pemilik),
        // Tahap 3
        get_("/produk", Semua),
        get_("/produk?q=teh&status=aktif&hal=1", Semua),
        get_("/produk/baru", Pemilik),
        post_("/produk", "", Pemilik),
        get_(format!("/produk/{p}/ubah"), Pemilik),
        post_(format!("/produk/{p}"), "", Pemilik),
        post_(format!("/produk/{p}/aktif"), "aktif=true", Pemilik),
        get_("/kategori", Pemilik),
        post_("/kategori", "", Pemilik),
        post_(format!("/kategori/{k}"), "", Pemilik),
        // Tahap 4
        get_("/stok/masuk", Semua),
        post_("/stok/masuk", "", Semua),
        get_("/stok/penyesuaian", Pemilik),
        post_("/stok/penyesuaian", "", Pemilik),
        get_("/stok/mutasi", Pemilik),
        get_("/stok/menipis", Semua),
        // Tahap 5
        get_("/kasir", Semua),
        get_("/kasir/cari?q=teh", Semua),
        post_("/kasir/scan", "q=teh", Semua),
        post_("/kasir/keranjang", format!("produk_id={p}&jumlah=1"), Semua),
        post_(format!("/kasir/keranjang/{p}"), "jumlah=2", Semua),
        post_(
            "/kasir/ringkasan",
            "diskon=0&metode_bayar=tunai&dibayar=",
            Semua,
        ),
        post_("/kasir/kosongkan", "", Semua),
        post_(
            "/kasir/bayar",
            "diskon=0&metode_bayar=tunai&dibayar=0",
            Semua,
        ),
        get_(format!("/transaksi/{t}/struk"), Semua),
        get_("/pengaturan", Pemilik),
        post_("/pengaturan", "", Pemilik),
        // Tahap 6
        get_("/transaksi", Semua),
        get_(format!("/transaksi/{t}"), Semua),
        get_("/dasbor", Pemilik),
        get_("/laporan/penjualan", Pemilik),
        get_("/laporan/penjualan.csv", Pemilik),
        // Rute yang menghapus atau membatalkan data diletakkan di akhir.
        post_(format!("/transaksi/{t}/batal"), "alasan=Uji+akses", Pemilik),
        post_(format!("/kategori/{k}/hapus"), "", Pemilik),
        post_("/logout", "", Semua),
    ]
}

/// Sesi baru langsung lewat service, tanpa argon2, agar tes cepat. Setiap
/// request memakai sesi baru, sehingga `/logout` tidak memengaruhi baris lain.
async fn cookie_untuk(db: &PgPool, pengguna_id: i64) -> String {
    let token = services::auth::buat_sesi(db, pengguna_id, Utc::now(), 1)
        .await
        .unwrap();
    format!("{NAMA_COOKIE_SESI}={token}")
}

fn request(rute: &Rute, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(rute.metode).uri(&rute.path);
    if rute.metode == "POST" {
        builder = builder.header("content-type", "application/x-www-form-urlencoded");
    }
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    builder.body(Body::from(rute.body.clone())).unwrap()
}

fn golongkan(respons: &Respons) -> Hasil {
    let ke_login = respons.status == StatusCode::SEE_OTHER
        && respons.header("location") == Some("/login")
        && respons.header("set-cookie").is_none();
    if ke_login {
        Hasil::KeLogin
    } else if respons.status == StatusCode::FORBIDDEN {
        Hasil::Ditolak
    } else {
        Hasil::Diizinkan
    }
}

fn harapan(akses: Akses, sebagai: Sebagai) -> Hasil {
    match (akses, sebagai) {
        (Akses::Publik, _) => Hasil::Diizinkan,
        (_, Sebagai::Tamu) => Hasil::KeLogin,
        (Akses::Pemilik, Sebagai::Kasir) => Hasil::Ditolak,
        _ => Hasil::Diizinkan,
    }
}

#[sqlx::test]
async fn matriks_hak_akses_semua_rute(db: PgPool) {
    let d = siapkan(&db).await;
    let app = app_tes(db.clone());
    let rute = daftar_rute(&d);
    let mut gagal = Vec::new();

    // Kasir lebih dulu: pemilik membatalkan transaksi dan menghapus kategori.
    for sebagai in [Sebagai::Tamu, Sebagai::Kasir, Sebagai::Pemilik] {
        for r in &rute {
            let cookie = match sebagai {
                Sebagai::Tamu => None,
                Sebagai::Kasir => Some(cookie_untuk(&db, d.kasir).await),
                Sebagai::Pemilik => Some(cookie_untuk(&db, d.pemilik).await),
            };
            let respons = kirim(&app, request(r, cookie.as_deref())).await;
            let hasil = golongkan(&respons);
            let diharapkan = harapan(r.akses, sebagai);

            // "Diizinkan" juga berarti rutenya ada, datanya ditemukan, dan tidak
            // terjadi error server.
            let status_aneh = matches!(
                respons.status,
                StatusCode::NOT_FOUND
                    | StatusCode::METHOD_NOT_ALLOWED
                    | StatusCode::INTERNAL_SERVER_ERROR
            );
            if hasil != diharapkan || (hasil == Hasil::Diizinkan && status_aneh) {
                gagal.push(format!(
                    "{:?} {} {}: diharapkan {:?}, didapat {:?} (status {})",
                    sebagai, r.metode, r.path, diharapkan, hasil, respons.status
                ));
            }
        }
    }
    assert!(gagal.is_empty(), "\n{}", gagal.join("\n"));
}

#[sqlx::test]
async fn tamu_htmx_diarahkan_lewat_hx_redirect(db: PgPool) {
    let app = app_tes(db);
    for uri in ["/kasir/ringkasan", "/kasir/keranjang", "/transaksi/1/batal"] {
        let respons = kirim(&app, htmx(post_form(uri, "", None))).await;
        assert_eq!(respons.status, StatusCode::OK, "{uri}");
        assert_eq!(respons.header("hx-redirect"), Some("/login"), "{uri}");
    }
}
```
<!-- /berkas -->

Ada 47 kombinasi metode dan path, dan tiga peran (tamu, kasir, pemilik). Menulis
141 fungsi tes satu per satu melelahkan dan mudah ada yang terlewat. Tes berbasis
tabel memisahkan **data** dari **logika** (bab [A12](A12-tes.md)):

- `daftar_rute` adalah tabelnya: setiap baris berisi metode, path, isi form, dan
  siapa yang boleh mengakses.
- `harapan` adalah aturannya, cukup empat baris `match` atas *tuple*
  `(akses, sebagai)`.
- Perulangan di tes mengirim setiap request, menggolongkan hasilnya, lalu
  mengumpulkan **semua** kegagalan sebelum `assert!`. Jika ada tiga rute yang
  salah, ketiganya terlihat sekaligus.

Detail yang membuat tes ini dapat dipercaya:

- "Diizinkan" juga berarti statusnya bukan 404, 405, atau 500. Rute yang lupa
  didaftarkan akan ketahuan.
- `/logout` juga membalas 303 ke `/login`. Bedanya, logout mengirim `Set-Cookie`
  untuk menghapus cookie, sedangkan penolakan tamu tidak. `golongkan` memakai
  perbedaan itu.
- Setiap request memakai sesi baru yang dibuat langsung lewat
  `services::auth::buat_sesi`, tanpa argon2, sehingga tes cepat dan `/logout`
  tidak merusak baris berikutnya.
- Rute yang menghapus data (batal transaksi, hapus kategori) diletakkan di akhir
  daftar.

Menambah rute baru di masa depan cukup dengan menambah satu baris di tabel.

**Periksa:**

```bash
cargo test
```

<!-- uji: cargo test -->

Tes baru: `tests/akses.rs` `2 passed` dan `tests/keamanan.rs` `7 passed`. Jumlah
seluruh tes proyek kini 142.

## Langkah 7 — Pemeriksaan wajib dan commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git commit -m "Tahap 7: pengerasan kualitas dan keamanan"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-7` seperti di Langkah 10 bab B1.

<!-- cocokkan: tahap-7 -->

## Kesalahan umum

- **Tombol tidak bereaksi setelah CSP dipasang**: ada JavaScript inline. Buka
  console browser; pesannya "Refused to execute inline script". Pindahkan kodenya
  ke `static/app.js`.
- **Halaman error tanpa header keamanan**: `SetResponseHeaderLayer` dipasang di
  dalam (sebelum) `tampilkan_error`. Header dari layer dalam hilang saat penampil
  error membuat respons baru. Pasang header di luar penampil error.
- **`` use of deprecated associated function `TimeoutLayer::new` ``**: sejak
  `tower-http` 0.6.7, pakai `TimeoutLayer::with_status_code(status, durasi)`.
- **Tes berhenti selamanya (deadlock)**: memanggil `self.catatan()` dua kali
  dalam satu fungsi. Guard pertama masih memegang kunci, dan `Mutex` standar tidak
  bisa dikunci ulang oleh thread yang sama. Ambil guard sekali, lalu pakai
  variabel itu.
- **`future cannot be sent between threads safely` dengan catatan tentang
  `MutexGuard`**: guard dipegang melewati `.await` di handler async. Selesaikan
  pekerjaan dengan `Mutex` dalam fungsi biasa (bukan `async`), seperti
  `izinkan`, lalu baru `.await`. Penjelasannya ada di bab
  [A11](A11-async-dan-konkurensi.md).

## Latihan pengembangan

Tambahkan header `Permissions-Policy: camera=(), microphone=(), geolocation=()`
agar halaman tidak bisa meminta akses kamera, mikrofon, atau lokasi.

Petunjuk:

1. Tambahkan satu `.layer(SetResponseHeaderLayer::overriding(...))` di
   `src/routes/mod.rs`, di sebelah header keamanan lain. Nama header-nya tidak ada
   di `axum::http::header`, jadi pakai
   `HeaderName::from_static("permissions-policy")`.
2. Tambahkan pemeriksaannya di `cek_header_keamanan` di `tests/keamanan.rs`:

```rust
assert_eq!(
    respons.header("permissions-policy"),
    Some("camera=(), microphone=(), geolocation=()"),
    "{konteks}"
);
```

3. Jalankan `cargo test --test keamanan`. Tes `header_keamanan_di_semua_jenis_respons`
   memastikan header itu ada di halaman, file statis, redirect, dan halaman error.

## Titik periksa

```bash
git diff tahap-6 tahap-7 --stat
git diff tahap-6 tahap-7 -- src/routes/mod.rs src/error.rs src/services/batas_login.rs
```
