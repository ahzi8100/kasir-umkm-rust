# B1 — Fondasi (tag `tahap-1`)

Di tahap ini kita membuat kerangka aplikasi: server axum yang terhubung ke
PostgreSQL, menjalankan migrasi, merender template Askama, dan melayani file
statis. Belum ada fitur toko, tetapi semua "pipa" utamanya sudah tersambung.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-1
cp .env.example .env
docker compose up -d db
cargo run
```

- `http://localhost:3000` menampilkan **Toko Saya** (dibaca dari tabel `pengaturan_toko`).
- `http://localhost:3000/health` membalas `OK`. Matikan database
  (`docker compose stop db`) dan buka lagi: balasannya `503`, tetapi server tetap hidup.
- `http://localhost:3000/static/vendor/htmx.min.js` bisa diunduh.
- `cargo test` menjalankan unit test dan tes integrasi.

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
| Unit test | `src/util/rupiah.rs` | [A12](A12-tes.md) |

## Langkah membangun ulang

### 1. Proyek Cargo dan dependency

```bash
cargo init --name kasir-umkm
cargo add axum
cargo add tokio -F full
cargo add sqlx -F runtime-tokio,tls-rustls,postgres,chrono,migrate,macros
cargo add askama
cargo add serde -F derive
cargo add tower -F util
cargo add tower-http -F fs,trace,set-header,timeout,limit
cargo add tracing
cargo add tracing-subscriber -F env-filter
cargo add thiserror anyhow dotenvy chrono chrono-tz rand sha2 hex
cargo add --dev http-body-util
```

`argon2`, `axum-extra`, dan `csv` sengaja belum ditambahkan. Cargo versi baru
memberi peringatan untuk dependency yang belum dipakai, dan pemeriksaan wajib
kita menolak peringatan. Ketiganya ditambahkan di tahap yang memakainya.

Buat `.gitignore` berisi `/target` dan `.env`. File `.env` berisi rahasia dan
tidak pernah di-commit; yang di-commit adalah `.env.example`.

### 2. Database lewat Docker

`docker-compose.yml` hanya berisi service `db` (PostgreSQL 17) dengan volume
`data_db` agar data tidak hilang saat container dibuat ulang, dan healthcheck
`pg_isready`.

### 3. Konfigurasi: `src/config.rs`

Semua variabel dibaca sekali saat startup lalu divalidasi. Perhatikan trik
agar fungsi ini mudah dites:

```rust
// src/config.rs
pub fn dari_env() -> anyhow::Result<Config> {
    Config::dari_sumber(|nama| std::env::var(nama).ok())
}

pub fn dari_sumber(ambil: impl Fn(&str) -> Option<String>) -> anyhow::Result<Config> {
    // Nilai kosong ("") diperlakukan sama dengan tidak diisi.
    let baca = |nama: &str| {
        ambil(nama)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };

    let database_url = baca("DATABASE_URL").context("DATABASE_URL wajib diisi")?;
```

- `dari_sumber` menerima **closure** `ambil`. Di aplikasi, closure itu membaca
  environment; di tes, closure membaca `HashMap`. Tes tidak perlu mengubah
  environment proses, yang dipakai bersama oleh semua tes yang berjalan paralel.
- `.context("...")` dari `anyhow` mengubah `None` atau error menjadi error
  dengan pesan yang jelas. `anyhow` cocok untuk kode startup: kita hanya perlu
  pesan yang bagus, bukan jenis error yang bisa di-`match`.
- `Config` sengaja **tidak** memakai `#[derive(Debug)]` karena menyimpan
  password pemilik. Tanpa `Debug`, password tidak bisa tercetak ke log secara
  tidak sengaja.

### 4. State bersama: `src/state.rs`

```rust
// src/state.rs
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
}
```

axum meng-clone state untuk setiap request. `PgPool` sudah murah di-clone
(di dalamnya ada `Arc`). `Config` kita bungkus `Arc` agar clone hanya menambah
penghitung referensi, bukan menyalin semua string di dalamnya.

### 5. Error aplikasi: `src/error.rs`

Semua handler mengembalikan `Result<_, AppError>`. Dengan `#[from]`, operator
`?` otomatis mengubah `sqlx::Error` menjadi `AppError::Database`:

```rust
// src/error.rs
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("belum login")]
    BelumLogin,
    // ...
    #[error("error database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("error template: {0}")]
    Template(#[from] askama::Error),
    #[error("error internal: {0}")]
    Internal(String),
}
```

Masalahnya, respons yang benar bergantung pada request: request htmx yang
belum login harus dibalas header `HX-Redirect`, sedangkan request biasa
dibalas redirect 303. Padahal `IntoResponse::into_response(self)` tidak bisa
melihat request. Solusinya dua langkah:

1. `into_response` membuat respons sederhana dan menitipkan `ErrorTertunda`
   di `extensions` respons.
2. Middleware `tampilkan_error` membaca header request **sebelum** memanggil
   handler, lalu memeriksa titipan itu setelah handler selesai:

```rust
// src/error.rs
pub async fn tampilkan_error(request: Request, next: Next) -> Response {
    let htmx = views::adalah_htmx(request.headers());
    let respons = next.run(request).await;

    match respons.extensions().get::<ErrorTertunda>().cloned() {
        Some(error) => respons_error(error, htmx),
        None => respons,
    }
}
```

Error server (`Database`, `Template`, `Internal`) ditulis lengkap ke log, tetapi
pengguna hanya melihat pesan umum. Detail error bisa membocorkan struktur
database ke orang yang tidak berhak.

### 6. Template Askama dan `src/views.rs`

Template Askama dicek saat kompilasi: salah ketik nama field adalah error
compiler, bukan error saat aplikasi berjalan.

```rust
// src/routes/beranda.rs
#[derive(Template)]
#[template(path = "beranda/index.html")]
struct HalamanBeranda {
    layout: Layout,
    nama_toko: String,
}
```

`render()` di `src/views.rs` mengubah template menjadi `Html<String>`:

```rust
// src/views.rs
pub fn render(template: &impl Template) -> Result<Html<String>, AppError> {
    Ok(Html(template.render()?))
}
```

Filter kustom `rupiah` didaftarkan di modul `views::filters`. Askama mencari
filter kustom di path `filters::nama`, jadi file yang templatenya memakai filter
harus menulis `use crate::views::filters;`.

```rust
// src/views.rs
#[askama::filter_fn]
pub fn rupiah<T: Borrow<i64>>(nilai: T, _: &dyn askama::Values) -> askama::Result<String> {
    Ok(format_rupiah(*nilai.borrow()))
}
```

`Borrow<i64>` membuat filter menerima `i64` maupun `&i64`.

`templates/base.html` memuat meta berikut. Fitur *eval* htmx dimatikan supaya
nanti (Tahap 7) kita bisa memasang Content-Security-Policy yang melarang
JavaScript inline:

```html
<meta name="htmx-config" content='{"allowEval":false,"includeIndicatorStyles":false}'>
```

### 7. Format Rupiah: `src/util/rupiah.rs`

```rust
// src/util/rupiah.rs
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
    // ...
}
```

Uang **selalu** `i64` berisi Rupiah utuh. `f64` tidak bisa menyimpan semua
nilai desimal dengan tepat, sehingga lama-lama total belanja bisa meleset.

### 8. Router dan `main.rs`

`src/routes/mod.rs` menyusun rute dan middleware. Urutan `.layer()` penting:
layer yang ditambahkan belakangan membungkus layer sebelumnya.

```rust
// src/routes/mod.rs
Router::new()
    .route("/", get(beranda::index))
    .route("/health", get(beranda::health))
    .nest_service("/static", file_statis)
    .fallback(error::tidak_ditemukan)
    .layer(middleware::from_fn(error::tampilkan_error))
    .layer(trace)
    .with_state(state)
```

`src/main.rs` melakukan urutan startup: baca `.env` → tracing → pool database
(`acquire_timeout` 3 detik agar `/health` cepat membalas 503) →
`sqlx::migrate!()` → bind port → `axum::serve(...).with_graceful_shutdown(...)`.

`sqlx::migrate!()` menanam isi folder `migrations/` ke binary. File `build.rs`
meminta Cargo mengompilasi ulang jika folder itu berubah.

### 9. Tes

- Unit test ada di modul yang sama, di dalam `#[cfg(test)] mod tests`.
- Tes integrasi ada di `tests/`. `#[sqlx::test]` membuat database baru untuk
  setiap tes dan menjalankan migrasi otomatis, jadi tes tidak saling mengganggu.
- `tests/common/mod.rs` berisi `app_tes(db)` dan `kirim(&app, request)` yang
  memanggil router dengan `oneshot`, tanpa membuka port jaringan.

```rust
// tests/fondasi.rs
#[sqlx::test]
async fn health_membalas_503_jika_database_mati(db: PgPool) {
    let app = app_tes(db.clone());
    // Menutup pool meniru database yang tidak bisa dihubungi.
    db.close().await;
    let respons = kirim(&app, get("/health")).await;
    assert_eq!(respons.status, StatusCode::SERVICE_UNAVAILABLE);
}
```

## Kesalahan umum

- **`the name 'rupiah' is defined multiple times`**: `#[askama::filter_fn]`
  membuat item bernama sama dengan fungsinya. Jika di modul yang sama ada
  `use crate::util::rupiah;`, namanya bentrok. Impor fungsinya saja:
  `use crate::util::rupiah::format_rupiah;`.
- **`DATABASE_URL must be set`** saat `cargo test`: database belum menyala atau
  `.env` belum dibuat. Jalankan `docker compose up -d db` dan `cp .env.example .env`.
- **`error communicating with database: Connection refused`** saat `cargo run`:
  sama seperti di atas.
- **Migrasi baru tidak terpasang**: pastikan `build.rs` ada, lalu `cargo build`.
- **`manual implementation of .is_multiple_of()`** dari clippy: ganti
  `x % 3 == 0` dengan `x.is_multiple_of(3)`.
- **`unused dependency`**: hapus dulu dependency yang belum dipakai
  (`cargo remove nama`) dan tambahkan lagi saat dibutuhkan.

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

```bash
git diff tahap-0 tahap-1 --stat
git diff tahap-0 tahap-1 -- src/
```
