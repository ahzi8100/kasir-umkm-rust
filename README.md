# Kasir UMKM

Aplikasi web kasir dan stok untuk toko kecil, dibangun dengan Rust, axum, Askama,
htmx, dan PostgreSQL. HTML dirender di server; htmx hanya dipakai untuk
memperbarui sebagian halaman.

Rancangan lengkap ada di [`docs/PERANCANGAN.md`](docs/PERANCANGAN.md), dan
kemajuan pengerjaan di [`docs/PROGRES.md`](docs/PROGRES.md).

## Fitur

- **Kasir**: cari produk atau scan barcode, keranjang per kasir, diskon,
  pembayaran tunai/QRIS/transfer/debit dengan hitung kembalian, struk siap cetak
  (58 atau 80 mm), dan pintasan keyboard.
- **Produk dan kategori**: harga jual dan harga beli, barcode, satuan, stok
  minimum, aktif/nonaktif.
- **Stok**: barang masuk, stok opname, riwayat mutasi lengkap, dan daftar stok
  menipis. Stok hanya berubah lewat mutasi yang tercatat.
- **Transaksi**: riwayat dengan filter, detail, dan pembatalan yang
  mengembalikan stok.
- **Laporan**: dasbor hari ini dan tren 7 hari, laporan periode (omzet, laba
  kotor, per kategori, per metode bayar, produk terlaris), dan ekspor CSV untuk
  Excel.
- **Pengguna**: peran pemilik dan kasir, login dengan sesi cookie, pembatas
  login gagal. Kasir hanya melihat transaksinya sendiri.
- **Keamanan**: Content-Security-Policy ketat, cek Origin, password argon2,
  batas ukuran dan waktu request.

## Menjalankan di komputer sendiri

Prasyarat: Rust stable (lewat [rustup](https://rustup.rs)), Docker Desktop, dan Git.

```bash
cp .env.example .env          # lalu sesuaikan isinya
docker compose up -d db       # menyalakan PostgreSQL 17
cargo run                     # membuka server di http://localhost:3000
```

Buka `http://localhost:3000` dan login dengan `PEMILIK_USERNAME` dan
`PEMILIK_PASSWORD` dari `.env`. Akun pemilik dibuat otomatis saat database masih
kosong. Pemeriksaan kesehatan ada di `http://localhost:3000/health`.

Data contoh (5 kategori, 25 produk) untuk mencoba:

```bash
docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
```

## Pemeriksaan sebelum commit

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tes integrasi membutuhkan database yang menyala dan `DATABASE_URL` di `.env`.
Ketiga pemeriksaan yang sama dijalankan GitHub Actions di setiap push
(`.github/workflows/ci.yml`).

## Deploy

Produksi memakai `docker-compose.prod.yml`: aplikasi, PostgreSQL, dan Caddy
dengan HTTPS otomatis, plus `scripts/backup.sh` untuk backup harian.

```bash
cp .env.prod.example .env     # isi domain dan password
docker compose -f docker-compose.prod.yml up -d --build
```

Langkah lengkap (VPS, DNS, backup, restore, pembaruan, log) ada di
[`docs/DEPLOY.md`](docs/DEPLOY.md).

## Panduan belajar

Kode proyek ini juga bahan ajar Rust. Mulai dari
[`docs/panduan/README.md`](docs/panduan/README.md):

- **Bagian A** (A1–A13): dasar Rust dari nol, dengan latihan bertes otomatis di
  [`latihan-rust/`](latihan-rust/) (`cd latihan-rust && cargo test a01`) dan soal
  cek pemahaman di setiap bab. A13 menjelaskan dasar web dan SQL.
- **Bagian B** (B1–B8): membangun aplikasi ini sendiri, langkah demi langkah
  dari folder kosong, dengan titik periksa `cargo check`/`cargo test` di setiap
  langkah. Setiap tahap punya tag git (`git checkout tahap-3`).
- **Bagian C** dan [glosarium](docs/panduan/glosarium.md): ide fitur berikutnya,
  sumber belajar, dan daftar istilah.
