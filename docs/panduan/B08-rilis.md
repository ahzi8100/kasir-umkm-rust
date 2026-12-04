# B8 — Rilis dan deploy (tag `tahap-8`)

Aplikasinya sudah jadi dan sudah dikeraskan. Tahap ini membawanya ke server
sungguhan: image Docker produksi, HTTPS otomatis dengan Caddy, CI di GitHub
Actions, dan backup harian yang restore-nya sudah dibuktikan.

Langkah operasional di server (VPS, DNS, cron, pembaruan) ada di
[`docs/DEPLOY.md`](../DEPLOY.md). Bab ini menjelaskan *isi* file-file rilisnya
dan alasan di baliknya.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Build release dan `[profile.release]` | `Cargo.toml` | [A9](A09-modul-dan-crate.md) |
| `Cargo.lock` dan `--locked` | `Dockerfile`, CI | [A9](A09-modul-dan-crate.md) |
| Kompilasi di dalam container | `Dockerfile` | [A1](A01-persiapan.md) |
| Konfigurasi lewat environment | `src/config.rs`, `.env.prod.example` | [A6](A06-error.md) |
| Trait sebagai kemampuan: `IsTerminal` | `src/main.rs` | [A8](A08-trait-dan-generic.md) |

## Cara 1: mencoba hasil akhirnya dari tag

```bash
git checkout tahap-8
cp .env.prod.example .env.prod
# Ubah: DOMAIN=localhost, BASE_URL=https://localhost, isi kedua password.
ENV_FILE=.env.prod docker compose -f docker-compose.prod.yml --env-file .env.prod up --build
```

Buka `https://localhost`. Browser memberi peringatan karena sertifikatnya dari CA
lokal Caddy; terima untuk mencoba. `http://localhost` otomatis dialihkan ke
HTTPS.

File baru di tahap ini:

| File | Isi |
| --- | --- |
| `Dockerfile`, `.dockerignore` | image produksi dua tahap |
| `docker-compose.prod.yml` | `app`, `db`, `caddy` |
| `Caddyfile` | reverse proxy dan HTTPS |
| `.env.prod.example` | contoh konfigurasi produksi |
| `.github/workflows/ci.yml` | fmt, clippy, dan tes di setiap push |
| `scripts/backup.sh` | backup harian, simpan 14 hari |
| `docs/DEPLOY.md` | langkah deploy |

## Cara 2: membangun sendiri

Lanjutkan dari folder proyek Anda yang sudah selesai [B7](B07-keamanan.md). Untuk
mulai dari bab ini saja, ikuti petunjuk "Cara 2" di [B2](B02-login.md) dengan
tag `tahap-7`. Tahap ini hampir tidak mengubah kode Rust; sebagian besar isinya
file konfigurasi.

## Langkah 1 — Mode debug dan mode release

`cargo build` dan `cargo run` memakai profil **dev**: kompilasi cepat, program
lambat, dan penuh informasi debug. Untuk server dipakai profil **release**.

**Ganti isi `Cargo.toml`:** tambahkan bagian `[profile.release]` di akhir file.

<!-- beda: Cargo.toml tahap-7..tahap-8 -->
```diff
@@ -36,3 +36,13 @@ opt-level = 3
 
 [profile.dev.package.blake2]
 opt-level = 3
+
+# Profil untuk `cargo build --release` (dipakai Dockerfile).
+[profile.release]
+# Link-time optimization: compiler mengoptimasi lintas crate saat linking.
+# Binary lebih kecil dan sedikit lebih cepat; kompilasi release lebih lama.
+lto = "thin"
+# Satu unit kode per crate memberi optimasi terbaik, dengan kompilasi lebih lambat.
+codegen-units = 1
+# Buang simbol debug dari binary; ukurannya turun drastis.
+strip = true
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>Cargo.toml</code> setelah diubah</summary>

<!-- berkas: Cargo.toml dari tahap-8 -->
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

# Profil untuk `cargo build --release` (dipakai Dockerfile).
[profile.release]
# Link-time optimization: compiler mengoptimasi lintas crate saat linking.
# Binary lebih kecil dan sedikit lebih cepat; kompilasi release lebih lama.
lto = "thin"
# Satu unit kode per crate memberi optimasi terbaik, dengan kompilasi lebih lambat.
codegen-units = 1
# Buang simbol debug dari binary; ukurannya turun drastis.
strip = true
```
<!-- /berkas -->

</details>

- `lto = "thin"`: *link-time optimization*, compiler mengoptimasi lintas crate
  saat linking.
- `codegen-units = 1`: optimasi terbaik, kompilasi lebih lambat.
- `strip = true`: buang simbol debug; ukuran program turun drastis.
- `panic = "abort"` sengaja tidak dipakai. Dengan bawaan (`unwind`), panic di
  satu handler hanya menghentikan tugas tokio milik request itu, dan server tetap
  melayani request lain.

Ingat juga `[profile.dev.package.argon2] opt-level = 3` dari Tahap 2: profil
bisa diatur per crate.

`Cargo.lock` tidak berubah, karena tidak ada dependency baru.

**Periksa:**

```bash
cargo build --release
ls -lh target/release/kasir-umkm
```

<!-- uji: cargo build --release -q && ls -l target/release/kasir-umkm -->

Kompilasi release memakan waktu beberapa menit. Hasilnya program sekitar 9 MB
yang bisa dijalankan langsung: `./target/release/kasir-umkm`.

## Langkah 2 — Log tanpa kode warna di Docker

**Ganti isi `src/main.rs`:**

<!-- beda: src/main.rs tahap-7..tahap-8 -->
```diff
@@ -1,6 +1,7 @@
 //! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
 //! menjalankan migrasi, lalu menjalankan server sampai dihentikan.
 
+use std::io::IsTerminal;
 use std::time::Duration;
 
 use anyhow::Context;
@@ -23,6 +24,9 @@ async fn main() -> anyhow::Result<()> {
             EnvFilter::try_from_default_env()
                 .unwrap_or_else(|_| EnvFilter::new("kasir_umkm=info,tower_http=info")),
         )
+        // Warna hanya untuk terminal. Di Docker, output masuk ke file log, dan
+        // kode warna ANSI hanya membuatnya sulit dibaca.
+        .with_ansi(std::io::stdout().is_terminal())
         .init();
 
     let config = Config::dari_env().context("konfigurasi tidak valid, periksa file .env")?;
```
<!-- /beda -->

<details>
<summary>Isi lengkap <code>src/main.rs</code> setelah diubah</summary>

<!-- berkas: src/main.rs dari tahap-8 -->
```rust
//! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
//! menjalankan migrasi, lalu menjalankan server sampai dihentikan.

use std::io::IsTerminal;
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
        // Warna hanya untuk terminal. Di Docker, output masuk ke file log, dan
        // kode warna ANSI hanya membuatnya sulit dibaca.
        .with_ansi(std::io::stdout().is_terminal())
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

`IsTerminal` adalah trait dari pustaka standar. Setelah di-`use`, method
`is_terminal()` tersedia di `Stdout`. Warna log hanya dipakai jika output-nya
terminal. Tanpa ini, log di Docker penuh kode seperti `[2m...[0m`.

**Periksa:**

```bash
cargo build
```

<!-- uji: cargo build -->

## Langkah 3 — Dockerfile dua tahap

Image Rust resmi berisi compiler, linker, dan banyak pustaka. Ukurannya sekitar
1,5 GB, padahal untuk *menjalankan* aplikasi cukup programnya saja. Karena itu
build dibagi dua tahap.

**Buat `Dockerfile`:**

<!-- berkas: Dockerfile dari tahap-8 -->
```dockerfile
# syntax=docker/dockerfile:1
#
# Image produksi Kasir UMKM, dibangun dalam dua tahap (multi-stage):
#
# 1. "pembangun": image Rust resmi yang lengkap (compiler, linker, header C)
#    untuk mengompilasi binary release. Image ini besar, sekitar 1,5 GB.
# 2. "runtime": Debian slim yang hanya berisi binary dan folder static/.
#    Template Askama dan file migrasi sudah tertanam di dalam binary.
#
# Kedua tahap memakai Debian versi yang sama (bookworm), sehingga binary yang
# dikompilasi di tahap 1 cocok dengan pustaka C (glibc) di tahap 2.

# Versi Rust dikunci agar build ulang berbulan-bulan kemudian memakai compiler
# yang sama dengan yang sudah dites. Naikkan dengan sengaja, lalu tes ulang.
ARG RUST_VERSION=1.100

FROM rust:${RUST_VERSION}-bookworm AS pembangun
WORKDIR /app

# Hanya file yang dibutuhkan untuk kompilasi; lihat juga .dockerignore.
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY migrations migrations
COPY templates templates

# Cache mount BuildKit menyimpan crate yang sudah diunduh dan hasil kompilasi
# di antara build, sehingga build berikutnya hanya mengompilasi yang berubah.
# Folder target/ berada di cache, jadi binary disalin keluar sebelum RUN selesai.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/kasir-umkm /usr/local/bin/kasir-umkm

FROM debian:bookworm-slim AS runtime

# ca-certificates untuk koneksi TLS keluar, seandainya database dipindah ke
# layanan terkelola yang mewajibkan TLS. Zona waktu sudah tertanam (chrono-tz).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Pengguna biasa tanpa hak root dan tanpa shell login. Jika ada celah di
# aplikasi, penyerang hanya mendapat hak pengguna ini di dalam container.
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin kasir

WORKDIR /app
COPY --from=pembangun /usr/local/bin/kasir-umkm /usr/local/bin/kasir-umkm
COPY static static

USER kasir
ENV ALAMAT_SERVER=0.0.0.0:3000 \
    STATIC_DIR=/app/static \
    RUST_LOG=kasir_umkm=info,tower_http=info
EXPOSE 3000
CMD ["kasir-umkm"]
```
<!-- /berkas -->

Alasan di balik setiap bagian:

- **Hanya tahap terakhir yang menjadi image.** `COPY --from=pembangun` mengambil
  program dari tahap pertama; compiler-nya ditinggal. Image akhirnya sekitar
  140 MB.
- **Versi Debian sama di kedua tahap (`bookworm`).** Program Rust di Linux
  terhubung ke pustaka C sistem (glibc). Program yang dikompilasi di Debian baru
  bisa gagal jalan di Debian lama dengan error `GLIBC_2.xx not found`.
- **`templates/` dan `migrations/` hanya disalin ke tahap pembangun.** Askama
  menanam template ke dalam program saat kompilasi, dan `sqlx::migrate!()`
  menanam file migrasi. Yang dibaca dari disk saat berjalan hanya `static/`.
- **`--locked`**: build gagal jika `Cargo.lock` tidak cocok dengan
  `Cargo.toml`. Server memakai versi dependency yang persis sama dengan yang
  sudah dites.
- **Versi Rust dikunci (`1.100`).** Build ulang berbulan-bulan kemudian memakai
  compiler yang sama. Menaikkannya adalah keputusan sengaja.
- **Cache mount** (`--mount=type=cache`): crate yang sudah diunduh dan hasil
  kompilasi disimpan di antara build. Mengubah satu file `.rs` tidak
  mengompilasi ulang semua dependency.
- **Pengguna non-root** (`useradd ... kasir` lalu `USER kasir`): jika ada celah
  di aplikasi, penyerang hanya mendapat hak pengguna `kasir` di dalam container,
  bukan root.

**Buat `.dockerignore`:**

<!-- berkas: .dockerignore dari tahap-8 -->
```text
# Jangan kirim file ini ke Docker saat build: besar, tidak dibutuhkan, atau rahasia.
target
.git
.github
.env
.env.*
!.env.example
!.env.prod.example
docs
tests
latihan-rust
```
<!-- /berkas -->

`.dockerignore` mencegah `target/` (bisa berukuran beberapa GB), `.git`, dan file
`.env` ikut terkirim ke Docker saat build.

**Periksa:** buat image-nya.

```bash
docker build -t kasir-umkm .
docker images kasir-umkm
```

Build pertama memakan waktu lama karena semua dependency dikompilasi dalam mode
release. Ukuran image yang dilaporkan sekitar 140 MB.

## Langkah 4 — Konfigurasi produksi

Kode yang sama berjalan di laptop dan di server. Yang berbeda hanya environment:

| | Pengembangan | Produksi |
| --- | --- | --- |
| `BASE_URL` | `http://localhost:3000` | `https://toko.contoh.id` |
| `COOKIE_SECURE` | `false` | `true` |
| `DATABASE_URL` | `localhost:5432` | `db:5432` (nama service compose) |
| Sumber nilai | file `.env` lewat `dotenvy` | `env_file` dan `environment` di compose |

`src/config.rs` dari Tahap 1 sudah membaca semuanya dan menolak start dengan
pesan jelas jika ada yang salah. Di container tidak ada file `.env`;
`dotenvy::dotenv().ok()` mengabaikan file yang tidak ada, lalu nilai diambil dari
environment container.

**Buat `.env.prod.example`:**

<!-- berkas: .env.prod.example dari tahap-8 -->
```bash
# Contoh .env untuk produksi. Di server: cp .env.prod.example .env, lalu isi.
# Jangan pernah meng-commit .env yang sudah berisi password.

# Domain toko. Arahkan DNS A record domain ini ke IP server sebelum start.
DOMAIN=toko.contoh.id

# URL publik, harus sama persis dengan alamat di browser (dipakai cek Origin).
BASE_URL=https://toko.contoh.id

# Wajib true di produksi: cookie sesi hanya dikirim lewat HTTPS.
COOKIE_SECURE=true

# Password database. Pakai huruf dan angka saja, karena dirangkai ke URL.
# Buat dengan: openssl rand -hex 24
POSTGRES_PASSWORD=ganti-dengan-hasil-openssl-rand

# Akun pemilik pertama; hanya dipakai saat database masih kosong.
# Pakai password kuat, lalu ganti lagi dari menu Akun setelah login pertama.
PEMILIK_USERNAME=pemilik
PEMILIK_PASSWORD=ganti-dengan-password-kuat

ZONA_WAKTU=Asia/Jakarta
LAMA_SESI_JAM=12
RUST_LOG=kasir_umkm=info,tower_http=info

# DATABASE_URL, ALAMAT_SERVER, dan STATIC_DIR diatur oleh docker-compose.prod.yml.
```
<!-- /berkas -->

**Ganti isi `.gitignore`:** semua file `.env.*` diabaikan Git, kecuali kedua
file contoh.

<!-- beda: .gitignore tahap-7..tahap-8 -->
```diff
@@ -1,2 +1,6 @@
 /target
+latihan-rust/target
 .env
+.env.*
+!.env.example
+!.env.prod.example
```
<!-- /beda -->

<!-- berkas: .gitignore dari tahap-8 -->
```text
/target
latihan-rust/target
.env
.env.*
!.env.example
!.env.prod.example
```
<!-- /berkas -->

Baris `latihan-rust/target` untuk proyek latihan di repo panduan. Di proyek Anda
baris itu tidak berpengaruh, tetapi boleh ikut ditulis agar sama dengan tag.

## Langkah 5 — Compose produksi dan Caddy

**Buat `docker-compose.prod.yml`:**

<!-- berkas: docker-compose.prod.yml dari tahap-8 -->
```yaml
# Menjalankan Kasir UMKM di server produksi: aplikasi, database, dan Caddy.
#
#   docker compose -f docker-compose.prod.yml up -d --build
#
# Isi .env terlebih dahulu (salin dari .env.prod.example). Panduan lengkap ada
# di docs/DEPLOY.md.

# Nama proyek compose sendiri, agar container dan volume produksi tidak
# bertabrakan dengan docker-compose.yml (database pengembangan) di folder yang sama.
name: kasir-umkm-prod

# Driver log "local" merotasi file log otomatis (bawaan: 5 file × 20 MB per
# container). Driver bawaan Docker (json-file) tidak merotasi, sehingga log bisa
# memenuhi disk server setelah berbulan-bulan.
x-log: &log
  driver: local

services:
  app:
    build: .
    restart: unless-stopped
    logging: *log
    # Semua pengaturan aplikasi dibaca dari .env (atau file lain lewat ENV_FILE).
    env_file: ${ENV_FILE:-.env}
    environment:
      # Ditulis di sini agar selalu menunjuk ke service db di bawah, apa pun
      # isi DATABASE_URL di .env. Password diambil dari POSTGRES_PASSWORD.
      DATABASE_URL: postgres://kasir:${POSTGRES_PASSWORD:?isi POSTGRES_PASSWORD di .env}@db:5432/kasir
      ALAMAT_SERVER: 0.0.0.0:3000
      STATIC_DIR: /app/static
    depends_on:
      db:
        condition: service_healthy
    # Tidak ada "ports": aplikasi hanya bisa dicapai lewat Caddy.

  db:
    image: postgres:17
    restart: unless-stopped
    logging: *log
    environment:
      POSTGRES_USER: kasir
      POSTGRES_PASSWORD: ${POSTGRES_PASSWORD:?isi POSTGRES_PASSWORD di .env}
      POSTGRES_DB: kasir
    volumes:
      - data_db:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U kasir -d kasir"]
      interval: 5s
      timeout: 5s
      retries: 10
    # Tidak ada "ports": database tidak terbuka ke internet.

  caddy:
    image: caddy:2
    restart: unless-stopped
    logging: *log
    ports:
      - "80:80"
      - "443:443"
      - "443:443/udp"
    environment:
      DOMAIN: ${DOMAIN:-localhost}
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      # Sertifikat HTTPS disimpan di volume agar tidak diminta ulang setiap restart.
      - data_caddy:/data
      - config_caddy:/config
    depends_on:
      - app

volumes:
  data_db:
  data_caddy:
  config_caddy:
```
<!-- /berkas -->

- **Hanya Caddy yang punya `ports`.** Database dan aplikasi hanya bisa dicapai
  dari jaringan internal Docker.
- **`condition: service_healthy`**: aplikasi baru start setelah `pg_isready`
  berhasil. Tanpa ini, aplikasi bisa gagal karena database belum siap menerima
  koneksi.
- **`restart: unless-stopped`**: container menyala lagi setelah crash atau
  server reboot.
- **`name: kasir-umkm-prod`**: tanpa nama ini, compose memakai nama folder, sama
  dengan `docker-compose.yml` pengembangan. Service `db` dan volume `data_db`
  keduanya akan bertabrakan, dan menjalankan stack produksi di laptop bisa
  mengganti database pengembangan.
- **`${POSTGRES_PASSWORD:?pesan}`** membuat compose langsung berhenti dengan pesan
  itu jika variabelnya kosong. `DATABASE_URL` dirangkai dari variabel yang sama,
  sehingga password database hanya ditulis sekali.
- **`logging: driver: local`**: log dirotasi otomatis agar tidak memenuhi disk.

**Buat `Caddyfile`:**

<!-- berkas: Caddyfile dari tahap-8 -->
```text
# Caddy: reverse proxy di depan aplikasi, dengan HTTPS otomatis.
#
# Untuk domain sungguhan (DOMAIN=toko.contoh.id), Caddy meminta sertifikat
# Let's Encrypt sendiri dan memperbaruinya otomatis. Untuk DOMAIN=localhost,
# Caddy memakai sertifikat dari CA lokalnya sendiri (browser akan memberi
# peringatan karena CA itu tidak dikenal). HTTP selalu dialihkan ke HTTPS.

{$DOMAIN:localhost} {
	# Kompres respons teks (HTML, CSS, JS) agar lebih cepat di koneksi lambat.
	encode zstd gzip

	# Teruskan semua request ke service "app" di jaringan Docker.
	reverse_proxy app:3000
}
```
<!-- /berkas -->

Beberapa baris ini cukup. Untuk domain sungguhan, Caddy meminta sertifikat Let's
Encrypt, memperbaruinya sebelum kedaluwarsa, dan mengalihkan HTTP ke HTTPS. Data
sertifikat disimpan di volume `data_caddy` agar tidak diminta ulang setiap
restart. Aplikasi sendiri tetap berbicara HTTP biasa di port 3000, jadi kode Rust
tidak perlu mengurus TLS.

**Periksa:** jalankan stack produksi di komputer sendiri.

```bash
cp .env.prod.example .env.prod
```

Ubah isi `.env.prod`: `DOMAIN=localhost`, `BASE_URL=https://localhost`, dan isi
kedua password. Lalu:

```bash
ENV_FILE=.env.prod docker compose -f docker-compose.prod.yml --env-file .env.prod up --build
```

Buka `https://localhost`. Browser memberi peringatan karena sertifikatnya dari CA
lokal Caddy; terima untuk mencoba. Login dengan akun pemilik dari `.env.prod`.
Hentikan dengan Ctrl+C. Stack produksi memakai volume sendiri, jadi database
pengembangan Anda tidak tersentuh.

## Langkah 6 — CI di GitHub Actions

**Buat `.github/workflows/ci.yml`:**

<!-- berkas: .github/workflows/ci.yml dari tahap-8 -->
```yaml
# CI: pemeriksaan wajib (bagian 2 dokumen perancangan) di setiap push dan
# pull request. Sebuah perubahan dianggap baik hanya jika ketiganya lulus.
name: CI

on:
  push:
  pull_request:

jobs:
  periksa:
    name: fmt, clippy, test
    runs-on: ubuntu-latest

    # PostgreSQL 17 sebagai service container. #[sqlx::test] membuat database
    # baru per tes dari DATABASE_URL, jadi pengguna "kasir" adalah superuser.
    services:
      postgres:
        image: postgres:17
        env:
          POSTGRES_USER: kasir
          POSTGRES_PASSWORD: kasir
          POSTGRES_DB: kasir
        ports:
          - 5432:5432
        options: >-
          --health-cmd "pg_isready -U kasir -d kasir"
          --health-interval 5s
          --health-timeout 5s
          --health-retries 10

    env:
      DATABASE_URL: postgres://kasir:kasir@localhost:5432/kasir
      CARGO_TERM_COLOR: always

    steps:
      - uses: actions/checkout@v5

      - name: Pasang Rust stable
        uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy

      # Menyimpan ~/.cargo dan target/ di antara run agar dependency tidak
      # dikompilasi ulang setiap kali.
      - uses: Swatinem/rust-cache@v2

      - name: Format
        run: cargo fmt --all -- --check

      - name: Clippy
        run: cargo clippy --all-targets -- -D warnings

      - name: Tes
        run: cargo test
```
<!-- /berkas -->

- **Service container** PostgreSQL 17 menyala di samping job, persis seperti
  `docker compose up -d db` di laptop. `#[sqlx::test]` membuat database baru per
  tes darinya.
- **`rust-cache`** menyimpan `~/.cargo` dan `target/` di antara run, jadi
  dependency tidak dikompilasi ulang setiap kali.
- CI memakai Rust **stable** terbaru, sedangkan Dockerfile mengunci versi. Lint
  clippy baru akan terlihat lebih dulu di CI, tanpa mengganggu build produksi.

Untuk melihatnya berjalan, buat repo di GitHub dan push proyek Anda. Tab
**Actions** di repo menampilkan setiap run. Langkah ini opsional; panduan tetap
bisa diselesaikan tanpa akun GitHub.

## Langkah 7 — Backup

**Buat `scripts/backup.sh`:**

<!-- berkas: scripts/backup.sh dari tahap-8 -->
```bash
#!/usr/bin/env bash
# Backup database Kasir UMKM: pg_dump terkompresi bertanggal, simpan 14 hari.
#
# Pemakaian (dari folder proyek di server):
#   scripts/backup.sh
#
# Pengaturan lewat environment (opsional):
#   DIR_BACKUP     folder tujuan            (bawaan: /var/backups/kasir)
#   SIMPAN_HARI    lama file disimpan        (bawaan: 14)
#   COMPOSE_FILE   file compose produksi     (bawaan: docker-compose.prod.yml)
#
# Contoh jadwal cron harian pukul 02.30 (crontab -e):
#   30 2 * * * cd /opt/kasir-umkm-rust && scripts/backup.sh >> /var/log/kasir-backup.log 2>&1
#
# Restore (hentikan aplikasi dulu agar tidak ada yang menulis):
#   docker compose -f docker-compose.prod.yml stop app
#   gunzip -c /var/backups/kasir/kasir-YYYYMMDD-HHMMSS.sql.gz \
#     | docker compose -f docker-compose.prod.yml exec -T db \
#       psql -U kasir -d kasir -v ON_ERROR_STOP=1 --single-transaction
#   docker compose -f docker-compose.prod.yml start app

set -euo pipefail

DIR_BACKUP=${DIR_BACKUP:-/var/backups/kasir}
SIMPAN_HARI=${SIMPAN_HARI:-14}
COMPOSE_FILE=${COMPOSE_FILE:-docker-compose.prod.yml}

# Jalankan dari folder proyek, di mana pun skrip ini dipanggil.
cd "$(dirname "$0")/.."

mkdir -p "$DIR_BACKUP"
file="$DIR_BACKUP/kasir-$(date +%Y%m%d-%H%M%S).sql.gz"

# Tulis ke file sementara dulu. Jika pg_dump gagal di tengah jalan, file
# setengah jadi dihapus dan tidak pernah terlihat seperti backup yang sah.
trap 'rm -f "$file.tmp"' EXIT

# --clean --if-exists: file backup menghapus tabel lama sebelum membuatnya
# lagi, sehingga bisa langsung di-restore ke database yang sudah berisi.
docker compose -f "$COMPOSE_FILE" exec -T db \
  pg_dump -U kasir -d kasir --clean --if-exists --no-owner \
  | gzip > "$file.tmp"
mv "$file.tmp" "$file"

# Hapus backup yang berumur SIMPAN_HARI hari atau lebih.
find "$DIR_BACKUP" -name 'kasir-*.sql.gz' -type f -mtime "+$((SIMPAN_HARI - 1))" -delete

echo "$(date '+%Y-%m-%d %H:%M:%S') backup selesai: $file ($(du -h "$file" | cut -f1))"
```
<!-- /berkas -->

Jadikan file itu bisa dijalankan:

```bash
chmod +x scripts/backup.sh
```

Di Windows, `chmod` tidak tercatat oleh Git. Langkah 8 menandainya langsung di
Git dengan `git update-index --chmod=+x` setelah `git add`.

- `set -o pipefail`: jika `pg_dump` gagal, seluruh pipeline gagal, walaupun
  `gzip` di ujungnya berhasil.
- Tulis ke `.tmp`, lalu `mv`. File backup yang terlihat selalu utuh; `trap`
  menghapus file setengah jadi jika skrip gagal.
- `--clean --if-exists`: file backup menghapus tabel lama sebelum membuatnya
  lagi, sehingga bisa di-restore ke database kosong maupun yang masih berisi.
- `-mtime +13`: hapus file berumur 14 hari atau lebih.

Saat tahap ini dibangun, restore diuji dengan cara yang paling keras: volume
database produksi lokal dihapus total, PostgreSQL dinyalakan kosong, lalu backup
di-restore. Jumlah baris semua tabel dan checksum isi tabel `produk` dan
`transaksi` identik dengan sebelum backup. Langkah restore lengkapnya ada di
[`docs/DEPLOY.md`](../DEPLOY.md).

## Langkah 8 — Pemeriksaan wajib dan commit terakhir

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
git add -A
git update-index --chmod=+x scripts/backup.sh
git commit -m "Tahap 8: rilis dan deploy"
```

<!-- uji: cargo fmt --all -- --check && cargo clippy --all-targets -q -- -D warnings && cargo test -q -->

Bandingkan dengan tag `tahap-8` seperti di Langkah 10 bab B1. Satu-satunya
perbedaan yang wajar adalah folder `.github/` jika Anda tidak membuatnya.

<!-- cocokkan: tahap-8 -->

**Selesai.** Anda sudah membangun seluruh aplikasi kasir dari folder kosong
sampai siap di-deploy. Lanjutkan ke [C1 — Langkah lanjut](C01-langkah-lanjut.md)
untuk memilih fitur berikutnya yang dikerjakan sendiri.

## Kesalahan umum

- **`` version `GLIBC_2.38' not found `` saat container start**: tahap pembangun
  dan runtime memakai versi Debian berbeda, misalnya `rust:1` (Debian terbaru)
  dengan `debian:bookworm-slim`. Samakan keduanya.
- **`error: the lock file needs to be updated but --locked was passed`**:
  `Cargo.toml` diubah tanpa menjalankan `cargo build` di laptop. Jalankan
  `cargo build`, lalu commit `Cargo.lock`.
- **`template not found` saat kompilasi di Docker**: folder `templates/` lupa
  disalin ke tahap pembangun, atau tercantum di `.dockerignore`.
- **Halaman tanpa CSS di produksi**: `static/` tidak disalin ke tahap runtime,
  atau `STATIC_DIR` tidak menunjuk ke `/app/static`.
- **Build di VPS berhenti dengan `signal: 9, SIGKILL`**: kehabisan memori saat
  linking dengan LTO. Tambahkan swap (lihat `docs/DEPLOY.md`).
- **Semua form ditolak 403 setelah deploy**: `BASE_URL` tidak sama persis dengan
  alamat di browser. Cek Origin dari Tahap 2 bekerja sebagaimana mestinya.
- **`permission denied` saat menjalankan `scripts/backup.sh` di server**: bit
  executable tidak ikut ter-commit. Jalankan `git update-index --chmod=+x` lalu
  commit lagi.

## Latihan pengembangan

Tambahkan rute publik `GET /versi` yang membalas versi aplikasi dari
`Cargo.toml` (misalnya `0.1.0`), supaya setelah deploy mudah memeriksa versi
yang sedang berjalan.

Petunjuk:

1. Makro `env!("CARGO_PKG_VERSION")` menghasilkan versi dari `Cargo.toml` saat
   kompilasi, sebagai `&'static str`.
2. Tulis handler `pub async fn versi() -> &'static str` di
   `src/routes/beranda.rs`, lalu daftarkan di `src/routes/mod.rs`.
3. Tambahkan baris `get_("/versi", Publik),` di `daftar_rute` pada
   `tests/akses.rs`, agar matriks hak akses ikut memeriksanya.
4. Tes HTTP di `tests/keamanan.rs` atau file baru:

```rust
#[sqlx::test]
async fn versi_aplikasi(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/versi")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.body, env!("CARGO_PKG_VERSION"));
}
```

## Titik periksa

```bash
git diff tahap-7 tahap-8 --stat
git diff tahap-7 tahap-8 -- Dockerfile docker-compose.prod.yml .github/workflows/ci.yml
```
