# Panduan belajar Rust lewat proyek Kasir UMKM

Panduan ini mengajak Anda belajar Rust dari nol, lalu membangun ulang aplikasi
kasir dan stok ini tahap demi tahap. Di akhir panduan Anda memahami setiap file
di proyek ini dan bisa menambahkan fitur sendiri.

Aplikasi yang dibangun: kasir web untuk toko kecil, dengan login pemilik dan
kasir, data produk, stok yang tercatat lengkap, layar kasir yang bisa dipakai
dengan scanner barcode, struk, laporan penjualan, dan cara men-deploy-nya ke VPS.
Teknologinya Rust, axum, Askama, htmx, PostgreSQL, dan sqlx.

## Prasyarat

- **Komputer** Windows, Linux, atau macOS dengan RAM minimal 8 GB. Kompilasi Rust
  cukup berat.
- **Git**, untuk berpindah antartahap. Cukup tahu `clone`, `checkout`, dan `diff`.
- **Docker Desktop** (atau Docker Engine di Linux), untuk menjalankan PostgreSQL
  tanpa memasangnya langsung.
- **Pengalaman pemrograman dasar** dalam bahasa apa pun: variabel, fungsi,
  perulangan. Pengalaman Rust tidak diperlukan.
- **Dasar HTML dan SQL** sangat membantu di Bagian B, tetapi tidak wajib di awal.

Rust dan editor dipasang di bab [A1](A01-persiapan.md).

## Daftar isi

### Bagian A: dasar Rust

Setiap bab pendek, dengan contoh yang bisa dijalankan dan 2–3 latihan bertes
otomatis.

| Bab | Isi |
| --- | --- |
| [A1 — Persiapan](A01-persiapan.md) | rustup, cargo, VS Code, membaca pesan error |
| [A2 — Variabel dan tipe](A02-variabel-dan-tipe.md) | `let`, `mut`, tipe angka, overflow, mengapa uang bukan `f64` |
| [A3 — Fungsi dan alur](A03-fungsi-dan-alur.md) | fungsi, ekspresi, `if`, perulangan, `match` |
| [A4 — Ownership](A04-ownership.md) | move, `clone`, borrowing, `String` dan `&str` |
| [A5 — Struct dan enum](A05-struct-dan-enum.md) | struct, method, enum yang membawa data, `Option` |
| [A6 — Error](A06-error.md) | `Result`, operator `?`, `thiserror`, mengapa menghindari `unwrap` |
| [A7 — Koleksi dan iterator](A07-koleksi-dan-iterator.md) | `Vec`, `HashMap`, closure, `map`/`filter`/`sum` |
| [A8 — Trait dan generic](A08-trait-dan-generic.md) | trait, `impl Trait`, `derive`, `Display`, generic |
| [A9 — Modul dan crate](A09-modul-dan-crate.md) | `mod`, `pub`, `use`, `Cargo.toml`, crates.io |
| [A10 — Lifetime](A10-lifetime.md) | alasan lifetime ada, `<'a>`, `'static` |
| [A11 — Async dan konkurensi](A11-async-dan-konkurensi.md) | `async`/`await`, tokio, `spawn`, `Arc`, `Mutex` |
| [A12 — Tes](A12-tes.md) | `#[test]`, `assert_eq!`, tes integrasi, tes berbasis tabel |

### Bagian B: membangun aplikasi kasir

Satu bab untuk setiap tahap pembangunan, masing-masing dengan tag Git.

| Bab | Tag | Hasil |
| --- | --- | --- |
| [B1 — Fondasi](B01-fondasi.md) | `tahap-1` | server axum, PostgreSQL, migrasi, template, health check |
| [B2 — Pengguna, login, dan hak akses](B02-login.md) | `tahap-2` | login, sesi cookie, peran pemilik dan kasir, CSRF |
| [B3 — Kategori dan produk](B03-produk.md) | `tahap-3` | CRUD produk, pencarian dengan htmx, paginasi |
| [B4 — Manajemen stok](B04-stok.md) | `tahap-4` | barang masuk, stok opname, riwayat mutasi |
| [B5 — Layar kasir dan transaksi](B05-kasir.md) | `tahap-5` | keranjang, pembayaran dalam satu transaksi database, struk |
| [B6 — Riwayat, pembatalan, dan laporan](B06-laporan.md) | `tahap-6` | dasbor, laporan per periode, ekspor CSV |
| [B7 — Pengerasan kualitas dan keamanan](B07-keamanan.md) | `tahap-7` | header keamanan, pembatas login, matriks hak akses |
| [B8 — Rilis dan deploy](B08-rilis.md) | `tahap-8` | Dockerfile, Caddy dan HTTPS, CI, backup |

### Bagian C dan rujukan

- [C1 — Langkah lanjut](C01-langkah-lanjut.md): rangkuman, ide fitur berikutnya,
  dan sumber belajar resmi.
- [Glosarium](glosarium.md): istilah teknis dengan penjelasan singkat.

## Urutan yang disarankan

1. Kerjakan **A1 sampai A12** berurutan, termasuk latihannya. Setiap bab bisa
   selesai dalam satu sampai dua jam.
2. Lanjutkan **B1 sampai B8**. Setiap bab B diawali tabel "Konsep Rust yang
   dipakai" yang menautkan kembali ke bab A. Buka lagi bab A itu jika ada yang
   lupa.
3. Tutup dengan **C1**, lalu pilih satu fitur baru untuk dikerjakan sendiri.

Jika Anda sudah pernah menulis Rust, Bagian A boleh dibaca sekilas saja.

## Dua cara mengikuti Bagian B

**Cara 1: membaca kode jadi.** Pindah ke tag tahap itu, jalankan aplikasinya,
lalu baca bab B sambil membuka file yang dirujuk. Cara ini lebih cepat dan cocok
untuk memahami arsitektur.

**Cara 2: membangun ulang.** Buat folder kosong, lalu ikuti bagian "Langkah
membangun ulang" di setiap bab B. Setelah selesai, bandingkan hasil Anda dengan
tag. Cara ini lebih lama, tetapi paling banyak mengajarkan, karena Anda akan
bertemu sendiri dengan error compiler yang dibahas di bagian "Kesalahan umum".

Keduanya boleh dicampur: bangun ulang tahap yang paling menarik, baca saja tahap
lainnya.

## Memakai tag Git

Setiap tahap ditandai tag `tahap-1` sampai `tahap-9`. `tahap-0` berisi dokumen
perancangan saja, dan `tahap-9` adalah keadaan akhir lengkap dengan panduan ini.

```bash
git tag                          # daftar semua tag
git checkout tahap-3             # lihat kode persis di akhir Tahap 3
git switch main                  # kembali ke versi terbaru
```

`git checkout tahap-3` membuat Git berada dalam keadaan *detached HEAD*: Anda
melihat kode lama, tetapi tidak berada di cabang mana pun. Jika ingin
bereksperimen dan menyimpan perubahan, buat cabang sendiri:

```bash
git switch -c latihan-tahap-3 tahap-3
```

Melihat apa saja yang berubah dalam satu tahap:

```bash
git diff tahap-2 tahap-3 --stat             # daftar file yang berubah
git diff tahap-2 tahap-3 -- src/services/   # isi perubahan di satu folder
git show tahap-3:src/services/produk.rs     # satu file di tag tertentu
```

### Database saat berpindah ke tag lama

Aplikasi menjalankan migrasi otomatis saat start. Jika database Anda sudah
berisi migrasi dari tahap yang lebih baru, lalu Anda menjalankan kode tahap yang
lebih lama, startup gagal dengan pesan seperti:

```text
migration 4 was previously applied but is missing in the resolved migrations
```

sqlx menolak berjalan karena database memuat tabel yang tidak dikenal kode
lama. Cara termudah adalah mengosongkan database pengembangan (seluruh datanya
terhapus):

```bash
docker compose down -v
docker compose up -d db
```

## Proyek latihan `latihan-rust/`

Latihan Bagian A ada di proyek Cargo terpisah di root repo:

```text
latihan-rust/
├── Cargo.toml          dependency: thiserror dan tokio; fitur `solusi`
├── examples/           contoh yang dikutip di setiap bab A
└── src/
    ├── latihan/a01.rs  fungsi berisi todo!() beserta tesnya
    │   ...
    └── solusi/a01.rs   jawaban
```

```bash
cd latihan-rust
cargo test a04                    # tes latihan bab A4 saja
cargo test                        # semua latihan (gagal sampai dikerjakan)
cargo test --features solusi      # tes yang sama terhadap jawaban
cargo run --example a04_ownership # jalankan contoh bab A4
```

Tes gagal dengan pesan `not yet implemented` selama fungsi masih berisi
`todo!()`. Ganti `todo!()` dengan jawaban Anda, lalu jalankan tesnya lagi sampai
lulus. Lihat `src/solusi/` hanya setelah mencoba sendiri.

## Membaca cuplikan kode

- Baris pertama setiap cuplikan menyebut path file-nya, misalnya
  `// src/services/stok.rs`. Cuplikan Bagian B diambil dari kode asli pada tag
  tahap itu; cuplikan Bagian A diambil dari `latihan-rust/examples/`.
- `// ...` menandai bagian yang dilewati agar cuplikan tetap pendek.
- Cuplikan bertanda *garis besar* atau *diringkas* menunjukkan kerangka, bukan
  kode lengkap. Buka file aslinya untuk detailnya.
- Cuplikan tanpa path di bagian "Latihan pengembangan" adalah petunjuk jawaban,
  jadi memang belum ada di repo.

## Dokumen lain

- [`docs/PERANCANGAN.md`](../PERANCANGAN.md): rancangan lengkap, sumber
  kebenaran untuk aturan bisnis dan rute.
- [`docs/PROGRES.md`](../PROGRES.md): catatan per tahap, termasuk keputusan
  desain yang tidak ada di rancangan.
- [`docs/DEPLOY.md`](../DEPLOY.md): langkah deploy ke VPS.
