# Catatan Kemajuan

Satu entri per tahap, sesuai bagian 2 `docs/PERANCANGAN.md`.

## Catatan lingkungan pengerjaan

- Komputer pengerjaan (Windows 11) belum memiliki Rust maupun MSVC Build Tools.
  Agar sistem tidak diubah (Build Tools butuh beberapa GB dan hak admin), semua
  perintah `cargo` dijalankan di dalam container `rust:1-bookworm` (Rust 1.100.1)
  dengan folder proyek di-mount, terhubung ke jaringan Docker milik
  `docker compose` sehingga `DATABASE_URL=postgres://kasir:kasir@db:5432/kasir`.
  Contoh perintah yang setara dengan `cargo test` di komputer tanpa Rust:

  ```bash
  docker compose up -d db
  docker run --rm -v "$PWD":/work -w /work \
    -v kasir-target:/work/target -v kasir-cargo:/usr/local/cargo/registry \
    --network kasir-umkm-rust_default \
    -e DATABASE_URL=postgres://kasir:kasir@db:5432/kasir \
    rust:1-bookworm sh -c "rustup component add rustfmt clippy && cargo test"
  ```

  Untuk mengikuti panduan belajar, tetap pasang Rust lewat rustup
  (lihat `docs/panduan/A01-persiapan.md`).
- Tag `tahap-0` ditambahkan pada commit awal "Planning" agar perintah
  `git diff tahap-0 tahap-1` di bab B01 bisa dipakai.

## Tahap 1 — Fondasi

**Status:** selesai · tag `tahap-1`

**Yang dibangun**

- Proyek Cargo `kasir-umkm` (edition 2024) dengan dependency bagian 4.
- `docker-compose.yml` (PostgreSQL 17, volume `data_db`, healthcheck `pg_isready`).
- `src/config.rs`: membaca dan memvalidasi `.env`; aplikasi gagal start dengan pesan
  jelas jika `DATABASE_URL` hilang atau nilai lain tidak valid.
- `src/state.rs` (`AppState` dengan `PgPool` dan `Arc<Config>`), `src/error.rs`
  (`AppError` + middleware `tampilkan_error`), `src/views.rs` (`render()`, `Layout`,
  filter `rupiah` dan `tanggal`), `src/lib.rs` (`buat_app`), `src/main.rs` (tracing,
  pool, migrasi, graceful shutdown untuk Ctrl+C dan SIGTERM).
- Migrasi `migrations/0001_pengaturan.sql`.
- `templates/base.html` (dengan meta `htmx-config` yang mematikan eval), halaman
  error, komponen nav dan pesan, beranda sementara yang menampilkan `nama_toko`.
- `static/vendor/htmx.min.js` (htmx 2.0.11), `static/vendor/pico.min.css`
  (Pico CSS 2.1.1), `static/app.css`, `static/app.js`.
- `GET /health` (`SELECT 1` → `OK` atau 503) dan `GET /static/*`.
- `src/util/rupiah.rs` (`format_rupiah`, `parse_rupiah`) dan `src/util/waktu.rs`.
- `TraceLayer` mencatat setiap request (tanpa header, jadi cookie tidak masuk log).

**Cara mencoba**

```bash
cp .env.example .env
docker compose up -d db
cargo run
```

- Buka `http://localhost:3000` → tampil "Toko Saya".
- `curl http://localhost:3000/health` → `OK`.
- `curl -I http://localhost:3000/static/vendor/htmx.min.js` → `200`.
- `docker compose stop db`, lalu `curl -i http://localhost:3000/health` → `503`
  (server tetap hidup); `docker compose start db` → kembali `OK`.

**Tes:** unit test `format_rupiah`/`parse_rupiah`, konfigurasi, dan konversi zona
waktu; tes integrasi `tests/fondasi.rs` dan `tests/beranda_tahap1.rs` (health OK/503,
file statis, halaman 404, beranda).

**Keputusan di luar dokumen**

- Cargo 1.100 memberi peringatan `unused_dependencies` untuk crate yang belum
  dipakai. Supaya pemeriksaan wajib bebas peringatan, `argon2` dan `axum-extra`
  baru ditambahkan di Tahap 2, dan `csv` di Tahap 6.
- `build.rs` ditambahkan agar file migrasi baru memicu kompilasi ulang
  (`sqlx::migrate!()` menanam migrasi saat kompilasi).
- Error diubah menjadi respons dalam dua langkah: `IntoResponse` menitipkan
  informasi di extensions respons, lalu middleware `tampilkan_error` (yang bisa
  membaca header `HX-Request`) membentuk respons akhir sesuai tabel di bagian 6.
- Request htmx yang gagal validasi dibalas 200 dengan header
  `HX-Retarget: #pesan-htmx`, sehingga pesan tampil di kotak `#pesan-htmx` yang ada
  di setiap halaman.
- `htmx-config` juga mematikan `includeIndicatorStyles`; gaya `.htmx-indicator`
  ada di `app.css`.
- Request dengan header `HX-History-Restore-Request` dianggap request biasa
  (dijawab halaman penuh) agar tombol Back browser tidak menampilkan partial.
- `.gitattributes` memaksa akhir baris LF agar `cargo fmt` konsisten di Windows
  dan Linux.
