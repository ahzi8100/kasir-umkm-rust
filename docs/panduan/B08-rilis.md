# B8 — Rilis dan deploy (tag `tahap-8`)

Aplikasinya sudah jadi dan sudah dikeraskan. Tahap ini membawanya ke server
sungguhan: image Docker produksi, HTTPS otomatis dengan Caddy, CI di GitHub
Actions, dan backup harian yang restore-nya sudah dibuktikan.

Langkah operasional di server (VPS, DNS, cron, pembaruan) ada di
[`docs/DEPLOY.md`](../DEPLOY.md). Bab ini menjelaskan *isi* file-file rilisnya
dan alasan di baliknya.

## Hasil akhir dan cara mencobanya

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

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Build release dan `[profile.release]` | `Cargo.toml` | [A9](A09-modul-dan-crate.md) |
| `Cargo.lock` dan `--locked` | `Dockerfile`, CI | [A9](A09-modul-dan-crate.md) |
| Kompilasi di dalam container | `Dockerfile` | [A1](A01-persiapan.md) |
| Konfigurasi lewat environment | `src/config.rs`, `.env.prod.example` | [A6](A06-error.md) |
| Trait sebagai kemampuan: `IsTerminal` | `src/main.rs` | [A8](A08-trait-dan-generic.md) |

## Langkah membangun ulang

### 1. Mode debug dan mode release

`cargo build` dan `cargo run` memakai profil **dev**: kompilasi cepat, binary
lambat, dan penuh informasi debug. Untuk server dipakai profil **release**:

```toml
# Cargo.toml
[profile.release]
# Link-time optimization: compiler mengoptimasi lintas crate saat linking.
# Binary lebih kecil dan sedikit lebih cepat; kompilasi release lebih lama.
lto = "thin"
# Satu unit kode per crate memberi optimasi terbaik, dengan kompilasi lebih lambat.
codegen-units = 1
# Buang simbol debug dari binary; ukurannya turun drastis.
strip = true
```

Hasil di proyek ini: binary release sekitar 9 MB.

`panic = "abort"` sengaja tidak dipakai. Dengan bawaan (`unwind`), panic di satu
handler hanya menghentikan tugas tokio milik request itu, dan server tetap
melayani request lain.

Ingat juga `[profile.dev.package.argon2] opt-level = 3` dari Tahap 2: profil
bisa diatur per crate.

### 2. Dockerfile dua tahap

Image Rust resmi berisi compiler, linker, dan banyak pustaka. Ukurannya sekitar
1,5 GB, padahal untuk *menjalankan* aplikasi cukup binary-nya saja. Karena itu
build dibagi dua tahap:

```dockerfile
# Dockerfile
ARG RUST_VERSION=1.100

FROM rust:${RUST_VERSION}-bookworm AS pembangun
WORKDIR /app

COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY migrations migrations
COPY templates templates

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/kasir-umkm /usr/local/bin/kasir-umkm

FROM debian:bookworm-slim AS runtime
# ... ca-certificates, pengguna non-root ...
COPY --from=pembangun /usr/local/bin/kasir-umkm /usr/local/bin/kasir-umkm
COPY static static

USER kasir
```

Alasan di balik setiap baris:

- **Hanya tahap terakhir yang menjadi image.** `COPY --from=pembangun` mengambil
  binary dari tahap pertama; compiler-nya ditinggal. Image akhirnya sekitar
  140 MB.
- **Versi Debian sama di kedua tahap (`bookworm`).** Binary Rust di Linux
  terhubung ke pustaka C sistem (glibc). Binary yang dikompilasi di Debian baru
  bisa gagal jalan di Debian lama dengan error `GLIBC_2.xx not found`.
- **`templates/` dan `migrations/` hanya disalin ke tahap pembangun.** Askama
  menanam template ke dalam binary saat kompilasi, dan `sqlx::migrate!()`
  menanam file migrasi. Yang dibaca dari disk saat berjalan hanya `static/`.
- **`--locked`**: build gagal jika `Cargo.lock` tidak cocok dengan
  `Cargo.toml`. Server memakai versi dependency yang persis sama dengan yang
  sudah dites.
- **Versi Rust dikunci (`1.100`).** Build ulang berbulan-bulan kemudian memakai
  compiler yang sama. Menaikkannya adalah keputusan sengaja.
- **Cache mount** (`--mount=type=cache`): crate yang sudah diunduh dan hasil
  kompilasi disimpan di antara build. Mengubah satu file `.rs` tidak
  mengompilasi ulang semua dependency.
- **Pengguna non-root:**

  ```dockerfile
  RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin kasir
  ```

  Jika ada celah di aplikasi, penyerang hanya mendapat hak pengguna `kasir` di
  dalam container, bukan root.

`.dockerignore` mencegah `target/` (bisa berukuran beberapa GB), `.git`, dan
`.env` ikut terkirim ke Docker saat build.

### 3. Konfigurasi lewat environment

Kode yang sama berjalan di laptop dan di server. Yang berbeda hanya environment:

| | Pengembangan | Produksi |
| --- | --- | --- |
| `BASE_URL` | `http://localhost:3000` | `https://toko.contoh.id` |
| `COOKIE_SECURE` | `false` | `true` |
| `DATABASE_URL` | `localhost:5432` | `db:5432` (nama service compose) |
| Sumber nilai | file `.env` lewat `dotenvy` | `env_file` dan `environment` di compose |

`src/config.rs` dari Tahap 1 sudah membaca semuanya dengan `std::env::var` dan
menolak start dengan pesan jelas jika ada yang salah. Di container tidak ada
file `.env` (dikecualikan `.dockerignore`); `dotenvy::dotenv().ok()` mengabaikan
file yang tidak ada, lalu nilai diambil dari environment container.

Di compose, `DATABASE_URL` dirangkai dari `POSTGRES_PASSWORD`, sehingga password
database hanya ditulis sekali:

```yaml
# docker-compose.prod.yml
    environment:
      DATABASE_URL: postgres://kasir:${POSTGRES_PASSWORD:?isi POSTGRES_PASSWORD di .env}@db:5432/kasir
```

`${VAR:?pesan}` membuat compose langsung berhenti dengan pesan itu jika
variabelnya kosong.

Satu perubahan kecil di `main.rs`: warna log hanya dipakai jika output-nya
terminal.

```rust
// src/main.rs
use std::io::IsTerminal;
// ...
        .with_ansi(std::io::stdout().is_terminal())
```

`IsTerminal` adalah trait dari pustaka standar. Setelah di-`use`, method
`is_terminal()` tersedia di `Stdout`. Tanpa ini, log di Docker penuh kode seperti
`[2m...[0m`.

### 4. Compose produksi

```yaml
# docker-compose.prod.yml (diringkas)
name: kasir-umkm-prod

services:
  app:
    build: .
    restart: unless-stopped
    env_file: ${ENV_FILE:-.env}
    depends_on:
      db:
        condition: service_healthy
  db:
    image: postgres:17
    volumes:
      - data_db:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U kasir -d kasir"]
  caddy:
    image: caddy:2
    ports:
      - "80:80"
      - "443:443"
```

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
- **`logging: driver: local`**: log dirotasi otomatis agar tidak memenuhi disk.

### 5. Caddy dan HTTPS

```text
# Caddyfile
{$DOMAIN:localhost} {
	encode zstd gzip
	reverse_proxy app:3000
}
```

Empat baris ini cukup. Untuk domain sungguhan, Caddy meminta sertifikat Let's
Encrypt, memperbaruinya sebelum kedaluwarsa, dan mengalihkan HTTP ke HTTPS. Data
sertifikat disimpan di volume `data_caddy` agar tidak diminta ulang setiap
restart.

Aplikasi sendiri tetap berbicara HTTP biasa di port 3000. Pemisahan ini membuat
kode Rust tidak perlu mengurus TLS.

### 6. CI di GitHub Actions

```yaml
# .github/workflows/ci.yml (diringkas)
on:
  push:
  pull_request:

jobs:
  periksa:
    runs-on: ubuntu-latest
    services:
      postgres:
        image: postgres:17
        # ... user/password kasir, health check pg_isready ...
    env:
      DATABASE_URL: postgres://kasir:kasir@localhost:5432/kasir
    steps:
      - uses: actions/checkout@v5

      - name: Pasang Rust stable
        uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy

      - uses: Swatinem/rust-cache@v2

      - name: Format
        run: cargo fmt --all -- --check

      - name: Clippy
        run: cargo clippy --all-targets -- -D warnings

      - name: Tes
        run: cargo test
```

- **Service container** PostgreSQL 17 menyala di samping job, persis seperti
  `docker compose up -d db` di laptop. `#[sqlx::test]` membuat database baru per
  tes darinya.
- **`rust-cache`** menyimpan `~/.cargo` dan `target/` di antara run, jadi
  dependency tidak dikompilasi ulang setiap kali.
- CI memakai Rust **stable** terbaru, sedangkan Dockerfile mengunci versi.
  Lint clippy baru akan terlihat lebih dulu di CI, tanpa mengganggu build
  produksi.

### 7. Backup dan restore

```bash
# scripts/backup.sh (inti)
set -euo pipefail
trap 'rm -f "$file.tmp"' EXIT

docker compose -f "$COMPOSE_FILE" exec -T db \
  pg_dump -U kasir -d kasir --clean --if-exists --no-owner \
  | gzip > "$file.tmp"
mv "$file.tmp" "$file"

find "$DIR_BACKUP" -name 'kasir-*.sql.gz' -type f -mtime "+$((SIMPAN_HARI - 1))" -delete
```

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
`transaksi` identik dengan sebelum backup. Aplikasi langsung berjalan lagi,
bahkan sesi login lama tetap berlaku, karena tabel `sesi` ikut di-restore.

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
