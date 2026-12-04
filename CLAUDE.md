# CLAUDE.md

Ringkasan proyek untuk Claude Code. Rancangan lengkap ada di `docs/PERANCANGAN.md`
(sumber kebenaran), dan kemajuan per tahap di `docs/PROGRES.md`.

## Proyek

Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil. Rust (edition 2024),
axum, Askama, htmx, PostgreSQL 17, sqlx. HTML dirender di server; htmx hanya untuk
pembaruan sebagian halaman.

## Perintah penting

```bash
docker compose up -d db            # database pengembangan
cp .env.example .env               # sekali saja, lalu sesuaikan
cargo run                          # server di http://localhost:3000
cargo fmt --all -- --check         # pemeriksaan wajib 1
cargo clippy --all-targets -- -D warnings   # pemeriksaan wajib 2
cargo test                         # pemeriksaan wajib 3 (butuh DATABASE_URL)
docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql   # data demo
```

Tes integrasi memakai `#[sqlx::test]`, yang membuat database baru per tes dari
`DATABASE_URL`, jadi database harus menyala.

## Konvensi utama

- Lapisan: `routes/` (input, hak akses, render) → `services/` (logika + SQL) →
  database. Hanya `services/` yang menulis SQL; `services/` tidak memakai tipe axum.
- Nama domain dalam Bahasa Indonesia (tabel, kolom, struct, fungsi, rute, teks UI).
  Komentar dan pesan commit juga Bahasa Indonesia.
- Uang: `i64` Rupiah utuh (`BIGINT`), operasi `checked_*`, tampil lewat filter
  `rupiah`. Jangan pernah `f32`/`f64`.
- Waktu: simpan UTC (`TIMESTAMPTZ`), tampilkan di zona toko (`ZONA_WAKTU`).
  Fungsi yang butuh "sekarang" menerimanya sebagai parameter.
- Stok hanya berubah lewat `services::stok::ubah_stok`, yang selalu mencatat mutasi.
- Query memakai `sqlx::query_as::<_, T>()` dengan parameter bind `$1`; dilarang
  merangkai SQL dari input.
- Tanpa `unwrap()`/`expect()` di kode aplikasi (kecuali startup dan tes).
- Tanpa JavaScript inline (tanpa `onclick`, `<script>` inline, `hx-on`); semua JS
  di `static/app.js`.
- Setiap modul diawali komentar `//!`. Kode adalah bahan ajar: utamakan kejelasan.
- Jangan mengubah migrasi yang sudah dijalankan; buat migrasi baru.
- Jangan meng-commit `.env` atau rahasia.
- Akhir tahap: commit `tahap-N: <ringkasan>`, tag `tahap-N`, perbarui
  `docs/PROGRES.md`, tulis bab panduan `docs/panduan/B0N-*.md`.
