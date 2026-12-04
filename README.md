# Kasir UMKM

Aplikasi web kasir dan stok untuk toko kecil, dibangun dengan Rust, axum, Askama,
htmx, dan PostgreSQL.

Rancangan lengkap ada di [`docs/PERANCANGAN.md`](docs/PERANCANGAN.md), dan
kemajuan pengerjaan di [`docs/PROGRES.md`](docs/PROGRES.md).

## Menjalankan di komputer sendiri

Prasyarat: Rust stable (lewat [rustup](https://rustup.rs)), Docker Desktop, dan Git.

```bash
cp .env.example .env          # lalu sesuaikan isinya
docker compose up -d db       # menyalakan PostgreSQL 17
cargo run                     # membuka server di http://localhost:3000
```

Buka `http://localhost:3000`. Pemeriksaan kesehatan ada di `http://localhost:3000/health`.

## Pemeriksaan sebelum commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tes integrasi membutuhkan database yang menyala dan `DATABASE_URL` di `.env`.
