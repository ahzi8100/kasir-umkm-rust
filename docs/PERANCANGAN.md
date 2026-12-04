# Dokumen Perancangan Sistem Kasir & Stok UMKM

Dec 4, 2026 · @Azhi

## 1. Ringkasan proyek

Kasir UMKM adalah aplikasi web kasir dan stok untuk toko kecil, dibangun dengan Rust, axum, Askama, htmx, dan PostgreSQL. Claude Code membangun seluruh proyek berdasarkan dokumen ini, lalu menulis panduan belajar yang diawali dasar-dasar Rust, sehingga pemilik proyek bisa mengikuti dan membangunnya ulang sendiri.

### Keputusan desain utama

- **Render di server.** HTML dirender Rust dengan Askama, dan htmx memperbarui sebagian halaman. Hampir tanpa JavaScript, dan cukup satu aplikasi untuk di-deploy.
- **Sesi berbasis cookie, bukan JWT.** Cara ini paling cocok untuk aplikasi yang dirender di server. JWT baru dipakai jika nanti ada API untuk aplikasi Android.
- **Uang disimpan sebagai bilangan bulat Rupiah** (`i64` / `BIGINT`), tidak pernah `f64`.
- **Stok hanya berubah lewat satu fungsi** yang selalu mencatat mutasi, sehingga setiap perubahan bisa ditelusuri.
- **Transaksi penjualan bersifat atomik.** Stok, transaksi, dan keranjang berubah bersama, atau tidak berubah sama sekali.
- **Login dikerjakan lebih awal (Tahap 2)** agar setiap fitur sejak awal tahu siapa penggunanya.
- **Proyek dibangun utuh, lalu dijadikan bahan belajar.** Claude Code mengerjakan semua tahap tanpa berhenti, memberi tag Git di setiap tahap, dan menulis panduan belajar (bagian 13).

### Cara memakai dokumen ini dengan Claude Code

1. Pasang prasyarat: Rust (lewat rustup), Docker Desktop, Git, dan Claude Code. Pastikan Docker sudah menyala sebelum mulai.
2. Buat folder kosong `kasir-umkm`. Ekspor dokumen ini ke Markdown, lalu simpan sebagai `kasir-umkm/docs/PERANCANGAN.md`.
3. Buka terminal di folder itu, jalankan `claude`, lalu kirim perintah pertama di bawah. Claude Code akan meminta izin menjalankan perintah seperti `cargo`, `docker`, dan `git`; setujui agar pekerjaan tidak tertahan.
4. Jika sesi terhenti sebelum selesai, buka sesi baru dan kirim perintah lanjutan di bawah.
5. Setelah selesai, buka `docs/panduan/README.md` dan mulai belajar dari Bagian A (dasar-dasar Rust).
6. Jika rancangan perlu diubah, ubah dokumen ini dulu dan ekspor ulang, lalu minta Claude Code menyesuaikan proyeknya.

Perintah pertama untuk Claude Code:

```text
Baca docs/PERANCANGAN.md dengan teliti, lalu bangun seluruh proyek dari
Tahap 1 sampai Tahap 9 sesuai bagian 2 (Aturan kerja untuk Claude Code).
Jangan berhenti di antara tahap kecuali ada hambatan.
```

Perintah lanjutan jika sesi terhenti:

```text
Baca docs/PERANCANGAN.md dan docs/PROGRES.md, lalu lanjutkan dari tahap
yang belum selesai sesuai bagian 2.
```

## 2. Aturan kerja untuk Claude Code

Bagian ini adalah instruksi langsung untuk Claude Code: bangun seluruh proyek dari Tahap 1 sampai Tahap 9 secara berurutan, tanpa menunggu persetujuan di antara tahap.

### Alur kerja

1. Kerjakan tahap sesuai urutan di bagian 12, satu per satu, sampai Tahap 9 selesai.
2. Sebelum memulai sebuah tahap, baca ulang bagian yang relevan: model data (7), aturan bisnis (8), rute (9), dan antarmuka (10).
3. Jika dokumen ambigu atau bertentangan, pilih solusi paling sederhana yang konsisten dengan bagian 1, catat keputusannya di `docs/PROGRES.md`, lalu lanjutkan.
4. Berhenti dan bertanya hanya untuk keputusan yang sulit dibalik atau hambatan yang tidak bisa diatasi sendiri, misalnya Docker tidak menyala.
5. Tulis tes bersamaan dengan kode, bukan di akhir tahap.
6. Tahap selesai hanya jika semua kriteria selesai terpenuhi dan pemeriksaan wajib di bawah lulus tanpa error maupun peringatan.
7. Di akhir setiap tahap: commit dengan pesan `tahap-N: <ringkasan>`, beri tag Git `tahap-N`, perbarui `docs/PROGRES.md`, dan tulis bab panduan untuk tahap itu (bagian 13).
8. Jika sesi terputus, sesi baru membaca `docs/PROGRES.md`, lalu melanjutkan dari tahap yang belum selesai.

Pemeriksaan wajib:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

### Catatan kemajuan

`docs/PROGRES.md` berisi satu entri per tahap:

- Status (selesai atau sedang dikerjakan) dan tag Git-nya.
- Ringkasan yang dibangun dan file utama yang berubah.
- Cara mencoba secara manual: perintah, URL, dan langkah klik.
- Keputusan desain di luar dokumen ini, dependency tambahan, dan tes yang belum bisa dijalankan.

### Laporan akhir

Setelah Tahap 9, tulis laporan singkat dalam Bahasa Indonesia: apa yang sudah jadi, cara menjalankan aplikasi, cara memulai panduan belajar, dan hal yang belum diverifikasi.

### Gaya kode

- Kode juga menjadi bahan ajar. Utamakan kode yang jelas bagi pemula daripada kode yang cerdik, dan hindari makro buatan sendiri serta generic yang tidak perlu.
- Setiap modul diawali komentar `//!` singkat tentang tugasnya. Bagian yang memakai konsep Rust tidak trivial diberi komentar yang menjelaskan *mengapa*, bukan *apa*.
- Jangan memakai `unwrap()` atau `expect()` di kode aplikasi, kecuali saat startup (konfigurasi wajib) dan di dalam tes.
- Jangan menambah dependency di luar bagian 4 tanpa alasan, dan catat di `docs/PROGRES.md` jika menambah.
- Jangan pernah meng-commit `.env` atau rahasia apa pun.
- Jangan mengubah file migrasi yang sudah pernah dijalankan; buat migrasi baru.

### Lingkungan

- Database pengembangan dijalankan dengan `docker compose up -d db`. Tes integrasi membutuhkan `DATABASE_URL` yang mengarah ke database itu.
- Jika Docker tidak tersedia, berhenti dan minta pengguna menyalakannya, karena sebagian besar tes membutuhkan database.
- Jika jaringan untuk mengunduh file tidak tersedia, pakai alternatif yang disebut di tahap terkait dan catat di `docs/PROGRES.md`.

## 3. Tujuan, pengguna, dan cakupan

MVP ini harus membuat toko bisa berjualan, mengelola stok, dan membaca laporan dari satu aplikasi web.

### Tujuan

- Kasir mencatat penjualan dengan cepat (cari nama atau scan barcode), mencetak struk, dan stok berkurang otomatis.
- Pemilik mengelola produk dan stok, melihat omzet dan laba kotor, serta tahu barang mana yang harus dibeli ulang.
- Pengembang belajar Rust lewat praktik industri: arsitektur berlapis, database, keamanan, pengujian, CI, dan deploy.

### Peran pengguna

| Peran | Siapa | Hak akses |
| --- | --- | --- |
| `pemilik` | Pemilik atau manajer toko | Semua fitur: produk, kategori, stok, pengguna, laporan, pengaturan, pembatalan transaksi |
| `kasir` | Karyawan kasir | Layar kasir, transaksi miliknya sendiri, melihat produk, mencatat barang masuk, ganti password sendiri |

### Cakupan MVP

- Login dan logout dengan dua peran; pemilik mengelola akun kasir.
- Kategori dan produk: barcode opsional, harga jual, harga beli (modal), stok minimum, dan produk bisa dinonaktifkan.
- Stok: stok awal, barang masuk, penyesuaian (stok opname), riwayat mutasi, dan daftar stok menipis.
- Layar kasir: cari atau scan, keranjang, diskon nominal per transaksi, metode bayar (tunai, QRIS, transfer, debit; non-tunai hanya dicatat), kembalian, dan struk 58/80 mm.
- Riwayat dan detail transaksi; pembatalan oleh pemilik dengan stok kembali.
- Dasbor, laporan penjualan per periode, laba kotor, produk terlaris, dan ekspor CSV.
- Pengaturan toko: nama, alamat, telepon, catatan kaki struk, dan lebar kertas.
- Docker, CI GitHub Actions, dan panduan deploy ke VPS dengan HTTPS.

### Di luar cakupan MVP

Payment gateway dan QRIS dinamis, pajak (PPN), multi-cabang, pelanggan dan poin, pembelian ke supplier, retur sebagian, mode offline, aplikasi Android, dan stok desimal. Ide-ide ini dicatat di bagian 14.

### Batasan dan asumsi

- Satu toko per instalasi, sampai sekitar 10.000 produk dan 1.000 transaksi per hari.
- Rupiah tanpa desimal. Stok dan jumlah berupa bilangan bulat; barang curah dijual per kemasan atau satuan terkecil.
- Zona waktu toko bisa diatur, bawaannya `Asia/Jakarta` (WIB).
- Dipakai di browser modern pada laptop, PC, atau tablet.

## 4. Teknologi

Semua dependency ditambahkan dengan `cargo add` agar memakai versi stabil terbaru. Jika API-nya berbeda dari yang tersirat di dokumen ini, ikuti dokumentasi versi terpasang di docs.rs.

| Kebutuhan | Pilihan | Catatan |
| --- | --- | --- |
| Bahasa | Rust stable, edition 2024 |  |
| Web framework | `axum` | parameter path ditulis `/{id}`, dan extractor kustom ditulis tanpa makro async\_trait (keduanya aturan axum 0.8 ke atas) |
| Runtime async | `tokio` (fitur `full`) |  |
| Database | PostgreSQL 17 | dijalankan lewat Docker |
| Akses database | `sqlx` | query runtime `sqlx::query_as::<_, T>()` dengan `#[derive(sqlx::FromRow)]`, jadi kompilasi tidak butuh database; migrasi `sqlx::migrate!()` saat startup |
| Template HTML | `askama` | template dicek saat kompilasi; dirender manual ke `axum::response::Html`, tanpa crate integrasi |
| Interaktivitas | htmx 2.x | disimpan lokal di `static/vendor/` |
| CSS | Pico CSS 2.x + `static/app.css` | tanpa build step |
| Middleware | `tower` (fitur `util`), `tower-http` | fitur fs, trace, set-header, timeout, limit |
| Cookie | `axum-extra` (fitur `cookie`) |  |
| Password | `argon2` |  |
| Token sesi | `rand`, `sha2`, `hex` | token acak di cookie, hash SHA-256 di database |
| Waktu | `chrono`, `chrono-tz` | simpan UTC, tampilkan di zona waktu toko |
| Form | `serde` (fitur `derive`) |  |
| Error | `thiserror` di kode aplikasi, `anyhow` di startup |  |
| Konfigurasi | `dotenvy` |  |
| Logging | `tracing`, `tracing-subscriber` (fitur `env-filter`) |  |
| CSV | `csv` |  |
| Tes | `#[sqlx::test]`, `tower::ServiceExt::oneshot`, `http-body-util` |  |

Perintah awal (sesuaikan nama fitur jika berubah di versi terbaru):

```bash
cargo add axum
cargo add tokio -F full
cargo add sqlx -F runtime-tokio,tls-rustls,postgres,chrono,migrate,macros
cargo add askama
cargo add serde -F derive
cargo add tower -F util
cargo add tower-http -F fs,trace,set-header,timeout,limit
cargo add axum-extra -F cookie
cargo add tracing
cargo add tracing-subscriber -F env-filter
cargo add thiserror anyhow dotenvy chrono chrono-tz argon2 rand sha2 hex csv
cargo add --dev http-body-util
```

## 5. Arsitektur dan struktur folder

Aplikasi berupa satu server Rust dan satu database PostgreSQL. Setiap request mengalir dari middleware ke routes, lalu ke services, dan hanya services yang menjalankan SQL.

&#91;embedded content: arsitektur aplikasi · 5 lapisan, 3 bagian pendukung\]

Panah di tengah adalah jalur setiap request; kotak di kanan adalah bagian pendukung yang dipakai lapisan di sebelahnya.

### Aturan lapisan

- `routes/` membaca input, memeriksa hak akses, memanggil service, dan merender template. Lapisan ini tidak menulis SQL.
- `services/` berisi logika bisnis dan query SQL, termasuk transaksi database. Lapisan ini tidak memakai tipe axum dan tidak tahu soal HTML, sehingga bisa dites tanpa HTTP dan bisa dipakai ulang untuk API JSON nanti.
- `models/` berisi struct data dan enum yang dipakai kedua lapisan.
- `auth/` berisi autentikasi di sisi HTTP: extractor `PenggunaLogin` dan `Pemilik`, serta middleware cek `Origin`. Logika password dan sesi ada di `services/auth.rs`.
- Template Askama hanya menampilkan data; semua perhitungan dilakukan di Rust.
- Struct template didefinisikan di file `routes/<fitur>.rs` yang memakainya, sedangkan fungsi `render()` ada di `src/views.rs`.

### Struktur folder

```text
kasir-umkm/
├── Cargo.toml
├── CLAUDE.md                  ringkasan konvensi dan perintah (Tahap 1)
├── README.md
├── .env.example
├── docker-compose.yml         database untuk pengembangan
├── docker-compose.prod.yml    app + db + caddy (Tahap 8)
├── Dockerfile                 (Tahap 8)
├── Caddyfile                  (Tahap 8)
├── .github/workflows/ci.yml   (Tahap 8, diperluas di Tahap 9)
├── docs/
│   ├── PERANCANGAN.md         dokumen ini
│   ├── PROGRES.md             catatan kemajuan per tahap (bagian 2)
│   ├── DEPLOY.md              (Tahap 8)
│   └── panduan/               panduan belajar (bagian 13)
├── latihan-rust/              latihan dasar Rust, proyek Cargo terpisah (Tahap 9)
├── migrations/                0001–0004 (bagian 7)
├── scripts/
│   ├── seed_demo.sql          (Tahap 3)
│   └── backup.sh              (Tahap 8)
├── src/
│   ├── main.rs                startup: config, tracing, pool, migrasi, bootstrap, serve
│   ├── lib.rs                 pub fn buat_app(state: AppState) -> Router
│   ├── config.rs
│   ├── state.rs               AppState { db, config, ... }
│   ├── error.rs               AppError + IntoResponse
│   ├── views.rs               fungsi render() untuk template Askama
│   ├── auth/                  extractor PenggunaLogin & Pemilik, middleware Origin
│   ├── models/                struct dan enum: pengguna, produk, transaksi, ...
│   ├── services/              auth, produk, stok, keranjang, transaksi, laporan, pengaturan
│   ├── routes/                mod.rs (router) + satu file per fitur
│   └── util/                  rupiah.rs, waktu.rs, validasi.rs
├── templates/                 struktur lengkap di bagian 10
│   ├── base.html
│   ├── error.html
│   ├── komponen/              nav, pesan, paginasi, macros
│   └── <fitur>/               <halaman>.html dan partial _<potongan>.html
├── static/
│   ├── vendor/                htmx.min.js, pico.min.css
│   ├── app.css
│   ├── struk.css
│   └── app.js                 pintasan keyboard, notifikasi error, tombol cetak
└── tests/
    ├── common/mod.rs          helper bersama
    └── *.rs                   tes integrasi service dan HTTP
```

## 6. Konvensi teknis

Konvensi ini berlaku di semua tahap dan menjadi dasar review kode.

### Penamaan dan bahasa

- Nama domain dalam Bahasa Indonesia: tabel, kolom, struct, fungsi, rute, dan teks antarmuka (`produk`, `transaksi`, `buat_produk()`, `/produk/{id}/ubah`). Istilah Rust dan library tetap apa adanya.
- Tabel dan kolom memakai `snake_case` bentuk tunggal (`produk`, `transaksi_item`); kolom waktu berakhiran `_pada` (`dibuat_pada`).
- Komentar dan pesan commit dalam Bahasa Indonesia.

### Uang dan jumlah

- Uang bertipe `i64` di Rust dan `BIGINT` di database, dalam Rupiah utuh. Jangan pernah memakai `f32` atau `f64` untuk uang.
- Penjumlahan dan perkalian uang memakai `checked_add` dan `checked_mul`, sehingga overflow menjadi error, bukan angka yang salah.
- Tampilan memakai `format_rupiah`: `12500` menjadi `Rp12.500`, `-2500` menjadi `-Rp2.500`. Fungsi ini juga didaftarkan sebagai filter Askama.
- Input uang menerima `12500`, `12.500`, atau `Rp 12.500`. Buang `Rp`, spasi, dan titik, lalu parse; tolak koma dan nilai negatif.
- Stok dan jumlah item bertipe `i32` di Rust dan `INTEGER` di database.

### Waktu

- Simpan sebagai `TIMESTAMPTZ` (UTC); di Rust bertipe `chrono::DateTime<Utc>`.
- Tampilkan dan kelompokkan per hari dengan zona waktu toko (`ZONA_WAKTU`). Di SQL gunakan `(dibuat_pada AT TIME ZONE $1)::date`; filter rentang tanggal dikonversi ke batas UTC di Rust.
- Format tampilan: `04/12/2026 08:37`.
- Fungsi yang butuh waktu "sekarang" menerimanya sebagai parameter agar mudah dites.

### Input dan validasi

- Field form diterima sebagai `String` dalam struct `...Form` (`#[derive(Deserialize)]`). Fungsi `validasi()` lalu mengonversinya dan mengembalikan data bersih atau daftar error per field.
- Pesan error ramah dalam Bahasa Indonesia tampil di bawah field terkait, dan isian pengguna tidak hilang.
- Validasi di Rust adalah lapisan utama; constraint database (`CHECK`, `UNIQUE`, foreign key) adalah pengaman terakhir. Pelanggaran `UNIQUE` diterjemahkan menjadi pesan ramah, misalnya "Barcode sudah dipakai produk lain".

### Error

`AppError` (dengan `thiserror`) minimal punya varian `BelumLogin`, `Terlarang`, `TidakDitemukan`, `Validasi(String)`, `Konflik(String)`, `Database(sqlx::Error)`, `Template(askama::Error)`, dan `Internal(String)`. Handler mengembalikan `Result<impl IntoResponse, AppError>` dan memakai `?`.

| Varian | Request biasa | Request htmx |
| --- | --- | --- |
| `BelumLogin` | redirect 303 ke `/login` | 200 + header `HX-Redirect: /login` |
| `Terlarang` | 403, halaman ramah | 403 |
| `TidakDitemukan` | 404, halaman ramah | 404 |
| `Validasi`, `Konflik` | 422, halaman dengan pesan | 200 + partial berisi pesan |
| `Database`, `Template`, `Internal` | 500 dengan pesan umum; detail hanya di log | 500 |

### Pola htmx

- Handler memeriksa header `HX-Request`: jika ada, kirim partial; jika tidak, kirim halaman penuh berbasis `base.html`.
- Setelah aksi berhasil yang berpindah halaman, kirim header `HX-Redirect` untuk request htmx atau `303 See Other` untuk form biasa.
- Error validasi dikirim dengan status 200, karena htmx secara bawaan tidak menukar isi respons 4xx/5xx. Error lain ditangani `static/app.js` lewat event `htmx:responseError`, yang menampilkan notifikasi.
- Semua aksi yang mengubah data memakai `POST`; `GET` tidak boleh mengubah data.
- Tanpa JavaScript inline: tidak ada `onclick`, `<script>` inline, maupun atribut `hx-on`. Semua JavaScript ada di `static/app.js`, supaya Content-Security-Policy ketat bisa dipasang di Tahap 7.
- Matikan fitur eval htmx di `base.html` dengan `<meta name="htmx-config" content='{"allowEval":false}'>`. Akibatnya filter event seperti `keyup[key=='Enter']` tidak bisa dipakai; gunakan form dengan submit.
- Pesan sukses setelah redirect dikirim lewat `?pesan=<kode>` yang dipetakan ke teks tetap, bukan teks bebas dari URL.

### Keamanan sejak awal

- Semua query memakai parameter bind sqlx (`$1`); dilarang merangkai string SQL dari input.
- Askama meng-escape HTML otomatis; jangan memakai filter `safe` untuk data dari pengguna.
- Setiap handler non-publik memakai extractor `PenggunaLogin` atau `Pemilik`. Aturan kepemilikan data, misalnya kasir hanya melihat transaksinya sendiri, juga diperiksa di service.
- Cookie sesi memakai `HttpOnly`, `SameSite=Lax`, `Path=/`, dan `Secure` jika `COOKIE_SECURE=true`.
- Middleware cek `Origin`: request selain GET/HEAD yang membawa header `Origin` berbeda dari `BASE_URL` ditolak dengan 403.
- Password, token, dan hash tidak pernah ditulis ke log.

### Konfigurasi `.env`

Aplikasi gagal start dengan pesan jelas jika variabel wajib hilang atau tidak valid. `.env.example` di-commit, sedangkan `.env` masuk `.gitignore`.

| Variabel | Contoh | Keterangan |
| --- | --- | --- |
| `DATABASE_URL` | `postgres://kasir:kasir@localhost:5432/kasir` | wajib |
| `ALAMAT_SERVER` | `0.0.0.0:3000` |  |
| `BASE_URL` | `http://localhost:3000` | dipakai cek Origin |
| `ZONA_WAKTU` | `Asia/Jakarta` | `Asia/Makassar` untuk WITA, `Asia/Jayapura` untuk WIT |
| `LAMA_SESI_JAM` | `12` | masa berlaku sesi |
| `COOKIE_SECURE` | `false` | `true` di produksi (HTTPS) |
| `PEMILIK_USERNAME` | `pemilik` | dipakai hanya jika belum ada pengguna |
| `PEMILIK_PASSWORD` | `ganti-password-ini` | idem, minimal 8 karakter |
| `STATIC_DIR` | `static` | lokasi file statis |
| `RUST_LOG` | `kasir_umkm=debug,tower_http=info` |  |

## 7. Model data

Database terdiri dari sembilan tabel yang dibuat lewat empat migrasi; setiap migrasi ditambahkan pada tahap yang pertama kali membutuhkannya.

| Tabel | Isi | Berelasi ke | Migrasi (tahap) |
| --- | --- | --- | --- |
| `pengaturan_toko` | identitas toko dan pengaturan struk, satu baris |  | 0001 (1) |
| `pengguna` | akun pemilik dan kasir |  | 0002 (2) |
| `sesi` | sesi login yang aktif | `pengguna` | 0002 (2) |
| `kategori` | kategori produk |  | 0003 (3) |
| `produk` | katalog, harga, dan stok saat ini | `kategori` | 0003 (3) |
| `mutasi_stok` | jejak setiap perubahan stok | `produk`, `pengguna`, `transaksi` | 0003 (3) |
| `keranjang_item` | keranjang aktif per kasir | `pengguna`, `produk` | 0004 (5) |
| `transaksi` | kepala transaksi penjualan | `pengguna` | 0004 (5) |
| `transaksi_item` | baris barang per transaksi, dengan salinan harga | `transaksi`, `produk` | 0004 (5) |

Aturan umum:

- File migrasi ada di `migrations/` dengan nama `NNNN_deskripsi.sql` dan dijalankan otomatis saat startup.
- Kolom pilihan (`peran`, `jenis`, `metode_bayar`, `status`) disimpan sebagai `TEXT` dengan `CHECK`, lalu dipetakan ke enum Rust `Peran`, `JenisMutasi`, `MetodeBayar`, dan `StatusTransaksi`.
- Pemetaan tipe: `BIGSERIAL`/`BIGINT` → `i64`, `INTEGER` → `i32`, `SMALLINT` → `i16`, `TEXT` → `String`, `BOOLEAN` → `bool`, `TIMESTAMPTZ` → `DateTime<Utc>`, kolom nullable → `Option<T>`.
- Pencarian produk memakai `ILIKE '%kata%'`, cukup cepat untuk sekitar 10.000 produk tanpa indeks khusus.

### `0001_pengaturan.sql` (Tahap 1)

```sql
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

### `0002_pengguna_sesi.sql` (Tahap 2)

```sql
CREATE TABLE pengguna (
    id            BIGSERIAL PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,   -- huruf kecil, 3–32 karakter [a-z0-9_.]
    nama          TEXT NOT NULL,
    password_hash TEXT NOT NULL,          -- string PHC argon2
    peran         TEXT NOT NULL CHECK (peran IN ('pemilik', 'kasir')),
    aktif         BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE sesi (
    token_hash       TEXT PRIMARY KEY,    -- hex SHA-256 dari token di cookie
    pengguna_id      BIGINT NOT NULL REFERENCES pengguna (id) ON DELETE CASCADE,
    kedaluwarsa_pada TIMESTAMPTZ NOT NULL,
    dibuat_pada      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_sesi_pengguna ON sesi (pengguna_id);
```

### `0003_produk_stok.sql` (Tahap 3)

```sql
CREATE TABLE kategori (
    id   BIGSERIAL PRIMARY KEY,
    nama TEXT NOT NULL UNIQUE
);

CREATE TABLE produk (
    id              BIGSERIAL PRIMARY KEY,
    kategori_id     BIGINT REFERENCES kategori (id) ON DELETE SET NULL,
    barcode         TEXT UNIQUE,          -- NULL jika tidak ada; jangan simpan string kosong
    nama            TEXT NOT NULL,
    satuan          TEXT NOT NULL DEFAULT 'pcs',
    harga_jual      BIGINT NOT NULL CHECK (harga_jual > 0),
    harga_beli      BIGINT NOT NULL DEFAULT 0 CHECK (harga_beli >= 0),
    stok            INTEGER NOT NULL DEFAULT 0 CHECK (stok >= 0),
    stok_minimum    INTEGER NOT NULL DEFAULT 0 CHECK (stok_minimum >= 0),
    aktif           BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now(),
    diperbarui_pada TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE mutasi_stok (
    id           BIGSERIAL PRIMARY KEY,
    produk_id    BIGINT NOT NULL REFERENCES produk (id),
    jenis        TEXT NOT NULL CHECK (jenis IN ('stok_awal', 'masuk', 'penyesuaian', 'penjualan', 'pembatalan')),
    jumlah       INTEGER NOT NULL CHECK (jumlah <> 0),   -- positif bertambah, negatif berkurang
    stok_setelah INTEGER NOT NULL CHECK (stok_setelah >= 0),
    transaksi_id BIGINT,                                 -- foreign key ditambahkan di 0004
    pengguna_id  BIGINT NOT NULL REFERENCES pengguna (id),
    catatan      TEXT NOT NULL DEFAULT '',
    dibuat_pada  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_mutasi_produk ON mutasi_stok (produk_id, dibuat_pada DESC);
```

### `0004_transaksi.sql` (Tahap 5)

```sql
CREATE TABLE keranjang_item (
    pengguna_id      BIGINT NOT NULL REFERENCES pengguna (id) ON DELETE CASCADE,
    produk_id        BIGINT NOT NULL REFERENCES produk (id) ON DELETE CASCADE,
    jumlah           INTEGER NOT NULL CHECK (jumlah > 0),
    ditambahkan_pada TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (pengguna_id, produk_id)
);

CREATE TABLE transaksi (
    id              BIGSERIAL PRIMARY KEY,
    nomor           TEXT NOT NULL UNIQUE,   -- TRX-20261204-000123
    kasir_id        BIGINT NOT NULL REFERENCES pengguna (id),
    subtotal        BIGINT NOT NULL CHECK (subtotal >= 0),
    diskon          BIGINT NOT NULL DEFAULT 0 CHECK (diskon >= 0),
    total           BIGINT NOT NULL,
    metode_bayar    TEXT NOT NULL CHECK (metode_bayar IN ('tunai', 'qris', 'transfer', 'debit')),
    dibayar         BIGINT NOT NULL,
    kembalian       BIGINT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'selesai' CHECK (status IN ('selesai', 'batal')),
    alasan_batal    TEXT,
    dibatalkan_oleh BIGINT REFERENCES pengguna (id),
    dibatalkan_pada TIMESTAMPTZ,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT cek_total CHECK (diskon <= subtotal AND total = subtotal - diskon),
    CONSTRAINT cek_bayar CHECK (dibayar >= total AND kembalian = dibayar - total),
    CONSTRAINT cek_batal CHECK (
        status = 'selesai'
        OR (alasan_batal IS NOT NULL AND dibatalkan_oleh IS NOT NULL AND dibatalkan_pada IS NOT NULL)
    )
);

CREATE INDEX idx_transaksi_waktu ON transaksi (dibuat_pada);
CREATE INDEX idx_transaksi_kasir ON transaksi (kasir_id, dibuat_pada);

CREATE TABLE transaksi_item (
    id                BIGSERIAL PRIMARY KEY,
    transaksi_id      BIGINT NOT NULL REFERENCES transaksi (id),
    produk_id         BIGINT NOT NULL REFERENCES produk (id),
    nama_produk       TEXT NOT NULL,       -- salinan saat transaksi
    harga_satuan      BIGINT NOT NULL CHECK (harga_satuan > 0),
    harga_beli_satuan BIGINT NOT NULL CHECK (harga_beli_satuan >= 0),
    jumlah            INTEGER NOT NULL CHECK (jumlah > 0),
    subtotal          BIGINT NOT NULL,
    CONSTRAINT cek_subtotal_item CHECK (subtotal = harga_satuan * jumlah)
);

CREATE INDEX idx_item_transaksi ON transaksi_item (transaksi_id);
CREATE INDEX idx_item_produk ON transaksi_item (produk_id);

ALTER TABLE mutasi_stok
    ADD CONSTRAINT fk_mutasi_transaksi FOREIGN KEY (transaksi_id) REFERENCES transaksi (id);
```

## 8. Aturan bisnis

Setiap aturan di bagian ini wajib diikuti apa adanya dan harus punya minimal satu tes otomatis.

### 8.1 Stok

- `produk.stok` hanya boleh diubah oleh satu fungsi di `services/stok.rs`, misalnya `ubah_stok(tx, produk_id, jumlah, jenis, transaksi_id, pengguna_id, catatan)`. Dalam transaksi database yang sama, fungsi ini memperbarui stok dan menulis satu baris `mutasi_stok` berisi `stok_setelah`.
- Perubahan stok memakai update bersyarat di bawah agar aman dari race condition. Jika tidak ada baris yang kembali, stok tidak cukup dan fungsi mengembalikan `Konflik("Stok <nama produk> tidak cukup")`.

```sql
UPDATE produk
SET stok = stok + $1, diperbarui_pada = now()
WHERE id = $2 AND stok + $1 >= 0
RETURNING stok;
```

- Invarian: untuk setiap produk, `stok` sama dengan jumlah seluruh `mutasi_stok.jumlah` milik produk itu.
- Stok awal saat membuat produk dicatat sebagai mutasi `stok_awal`, hanya jika lebih dari 0.
- Barang masuk: jumlah harus lebih dari 0, boleh sekaligus memperbarui `harga_beli` produk, dan catatannya opsional (misalnya nama supplier).
- Penyesuaian (stok opname): pengguna mengisi stok fisik (0 atau lebih) dan alasan (wajib). Kunci baris produk dengan `SELECT ... FOR UPDATE`, lalu hitung selisih = stok fisik − stok sistem. Selisih 0 tidak dicatat; selain itu catat mutasi `penyesuaian` sebesar selisih.
- Form ubah produk tidak bisa mengubah stok.
- Produk tidak pernah dihapus permanen; gunakan `aktif = false`. Produk nonaktif hilang dari pencarian kasir, tetapi tetap tampil di riwayat dan laporan.
- Spasi di awal dan akhir barcode dibuang, dan barcode kosong disimpan sebagai `NULL`.

### 8.2 Keranjang

- Setiap kasir punya satu keranjang (`keranjang_item`) yang tetap tersimpan walaupun halaman di-refresh atau kasir logout.
- Menambah produk yang sudah ada di keranjang akan menambah jumlahnya: `INSERT ... ON CONFLICT (pengguna_id, produk_id) DO UPDATE SET jumlah = keranjang_item.jumlah + EXCLUDED.jumlah`.
- Jumlah yang melebihi stok saat itu ditolak dengan pesan "Stok tersisa N". Pemeriksaan final tetap dilakukan saat bayar.
- Mengubah jumlah menjadi 0 menghapus item.
- Harga di keranjang selalu harga produk terkini; harga baru dikunci saat transaksi dibuat.

### 8.3 Pembayaran (checkout)

Input pembayaran adalah `diskon` (0 sampai subtotal), `metode_bayar`, dan `dibayar` (wajib untuk tunai).

- Tunai: `dibayar` minimal sebesar total, dan `kembalian = dibayar − total`.
- Non-tunai: `dibayar = total` dan `kembalian = 0`; isian dibayar diabaikan.

Fungsi `services::transaksi::bayar` menjalankan langkah berikut dalam **satu transaksi database**:

1. Ambil item keranjang kasir beserta produknya, dan kunci baris produk dengan `FOR UPDATE` dalam urutan `produk.id` agar tidak terjadi deadlock.
2. Validasi: keranjang tidak kosong, semua produk aktif, stok cukup untuk setiap item, serta diskon dan pembayaran valid. Jika gagal, rollback dan kembalikan pesan yang menyebut produknya.
3. Hitung subtotal per item (`harga_jual × jumlah`), subtotal, total, dan kembalian dengan aritmetika `checked_*`.
4. Ambil id baru dengan `SELECT nextval('transaksi_id_seq')`, bentuk nomor `TRX-YYYYMMDD-NNNNNN` (tanggal di zona waktu toko, id 6 digit), lalu `INSERT` transaksi dengan id itu.
5. `INSERT` setiap `transaksi_item` dengan salinan `nama_produk`, `harga_satuan` (dari `harga_jual`), dan `harga_beli_satuan` (dari `harga_beli`).
6. Untuk setiap item, panggil `ubah_stok` dengan `-jumlah`, jenis `penjualan`, dan `transaksi_id`.
7. Hapus isi keranjang kasir.
8. Commit, lalu kembalikan id transaksi; handler membalas dengan `HX-Redirect: /transaksi/{id}/struk`.

Tombol Bayar memakai `hx-disabled-elt="this"` untuk mencegah klik ganda. Jika klik ganda tetap terjadi, permintaan kedua gagal dengan aman karena keranjang sudah kosong.

### 8.4 Pembatalan transaksi

- Hanya `pemilik` yang bisa membatalkan, hanya untuk transaksi berstatus `selesai`, dan alasan wajib diisi.
- Dalam satu transaksi database: kunci baris transaksi (`FOR UPDATE`), pastikan statusnya masih `selesai`, lalu ubah menjadi `batal` beserta `alasan_batal`, `dibatalkan_oleh`, dan `dibatalkan_pada`. Setelah itu panggil `ubah_stok` dengan `+jumlah` dan jenis `pembatalan` untuk setiap item.
- Membatalkan dua kali menghasilkan `Konflik` dan tidak menambah stok lagi.
- Struk dan detail transaksi yang batal menampilkan tanda **DIBATALKAN**.

### 8.5 Laporan

- Semua angka penjualan hanya menghitung transaksi berstatus `selesai`.
- Omzet = Σ `transaksi.total`. Laba kotor = omzet − Σ (`harga_beli_satuan × jumlah`). Rata-rata per transaksi = omzet ÷ jumlah transaksi, dibulatkan ke bawah, atau 0 jika tidak ada transaksi.
- Pengelompokan per hari memakai zona waktu toko. Contoh: transaksi pukul 00.30 WIB tanggal 4 tersimpan sebagai 17.30 UTC tanggal 3, tetapi harus masuk laporan tanggal 4.
- Produk terlaris diurutkan menurut jumlah terjual dalam periode, disertai nilai penjualannya (Σ subtotal item).
- Rincian per kategori memakai subtotal item sebelum diskon dan kategori produk saat ini. Diskon tampil sebagai baris tersendiri agar totalnya tetap sama dengan omzet.
- Rincian per metode bayar memakai `transaksi.total`.
- Rentang laporan maksimal 366 hari, dengan bawaan bulan berjalan.
- Ekspor CSV berisi satu baris per transaksi: tanggal, nomor, kasir, metode, subtotal, diskon, total, dan laba kotor. Pemisahnya `;` karena Excel berbahasa Indonesia memakai titik koma; encoding UTF-8 dengan BOM, angka tanpa pemisah ribuan, dan nama file `penjualan_<dari>_<sampai>.csv`.

### 8.6 Pengguna dan sesi

- Username berupa huruf kecil `[a-z0-9_.]`, 3–32 karakter, dan unik. Password minimal 8 karakter.
- Login gagal selalu menampilkan "Username atau password salah", termasuk untuk akun nonaktif. Jika username tidak ada, tetap jalankan verifikasi terhadap hash tiruan agar waktu responsnya sama.
- Hash dan verifikasi argon2 dijalankan di `tokio::task::spawn_blocking` karena berat untuk CPU.
- Login berhasil: buat token acak 32 byte, kirim sebagai cookie `sesi` dalam bentuk hex, dan simpan `sha256(token)` di tabel `sesi` dengan waktu kedaluwarsa sekarang + `LAMA_SESI_JAM`.
- Setiap request mencari sesi menurut hash token, lalu menolaknya jika sudah kedaluwarsa atau penggunanya nonaktif.
- Logout menghapus baris sesi dan cookie. Mengganti password sendiri menghapus semua sesi lain milik pengguna itu. Reset password oleh pemilik dan menonaktifkan pengguna menghapus semua sesi pengguna tersebut.
- Pemilik tidak bisa menonaktifkan dirinya sendiri, dan harus selalu ada minimal satu pemilik aktif.
- Bootstrap: saat startup, jika tabel `pengguna` kosong, buat akun pemilik dari `PEMILIK_USERNAME` dan `PEMILIK_PASSWORD`, lalu tulis peringatan di log agar password segera diganti. Jika tabel kosong dan variabel itu tidak ada, aplikasi gagal start dengan pesan jelas.
- Sesi kedaluwarsa dibersihkan oleh tugas latar (`tokio::spawn`) setiap jam.

## 9. Peta halaman dan rute

Semua halaman dan rute aplikasi ada di tabel ini, diurutkan menurut tahap pembuatannya. Akses "Semua" berarti pemilik dan kasir, dan "partial" berarti respons berupa potongan HTML untuk htmx.

| Metode dan path | Akses | Fungsi | Tahap |
| --- | --- | --- | --- |
| `GET /health` | Publik | cek aplikasi dan database; balas `OK` atau 503 | 1 |
| `GET /static/*` | Publik | file statis | 1 |
| `GET /login`, `POST /login` | Publik | halaman dan proses login | 2 |
| `POST /logout` | Semua | keluar | 2 |
| `GET /` | Semua | arahkan pemilik ke `/dasbor` dan kasir ke `/kasir` | 2 |
| `GET /akun/password`, `POST /akun/password` | Semua | ganti password sendiri, wajib mengisi password lama | 2 |
| `GET /pengguna`, `GET /pengguna/baru`, `POST /pengguna` | Pemilik | daftar dan tambah akun | 2 |
| `POST /pengguna/{id}/aktif` | Pemilik | aktifkan atau nonaktifkan akun | 2 |
| `POST /pengguna/{id}/reset-password` | Pemilik | atur password baru | 2 |
| `GET /produk?q=&kategori=&status=&hal=` | Semua | daftar dan cari produk; kasir hanya melihat | 3 |
| `GET /produk/baru`, `POST /produk` | Pemilik | tambah produk | 3 |
| `GET /produk/{id}/ubah`, `POST /produk/{id}` | Pemilik | ubah produk, tanpa stok | 3 |
| `POST /produk/{id}/aktif` | Pemilik | aktifkan atau nonaktifkan produk | 3 |
| `GET /kategori`, `POST /kategori` | Pemilik | daftar dan tambah kategori | 3 |
| `POST /kategori/{id}`, `POST /kategori/{id}/hapus` | Pemilik | ganti nama atau hapus kategori | 3 |
| `GET /stok/masuk`, `POST /stok/masuk` | Semua | catat barang masuk | 4 |
| `GET /stok/penyesuaian`, `POST /stok/penyesuaian` | Pemilik | stok opname | 4 |
| `GET /stok/mutasi?produk=&jenis=&dari=&sampai=` | Pemilik | riwayat mutasi stok | 4 |
| `GET /stok/menipis` | Semua | produk yang stoknya sama dengan atau di bawah stok minimum | 4 |
| `GET /kasir` | Semua | layar kasir | 5 |
| `GET /kasir/cari?q=` | Semua | hasil pencarian produk aktif, maksimal 20 (partial) | 5 |
| `POST /kasir/scan` | Semua | Enter di kotak cari: barcode yang cocok persis masuk keranjang, selain itu tampilkan hasil pencarian (partial) | 5 |
| `POST /kasir/keranjang` | Semua | tambah produk ke keranjang (partial) | 5 |
| `POST /kasir/keranjang/{produk_id}` | Semua | ubah jumlah; 0 berarti hapus (partial) | 5 |
| `POST /kasir/kosongkan` | Semua | kosongkan keranjang (partial) | 5 |
| `POST /kasir/ringkasan` | Semua | hitung ulang total dan kembalian (partial) | 5 |
| `POST /kasir/bayar` | Semua | buat transaksi, lalu `HX-Redirect` ke struk | 5 |
| `GET /transaksi/{id}/struk` | Semua † | struk siap cetak | 5 |
| `GET /pengaturan`, `POST /pengaturan` | Pemilik | pengaturan toko | 5 |
| `GET /transaksi?dari=&sampai=&kasir=&status=&hal=` | Semua † | riwayat transaksi | 6 |
| `GET /transaksi/{id}` | Semua † | detail transaksi | 6 |
| `POST /transaksi/{id}/batal` | Pemilik | batalkan transaksi | 6 |
| `GET /dasbor` | Pemilik | ringkasan hari ini, tren 7 hari, produk terlaris, stok menipis | 6 |
| `GET /laporan/penjualan?dari=&sampai=` | Pemilik | laporan periode | 6 |
| `GET /laporan/penjualan.csv?dari=&sampai=` | Pemilik | ekspor CSV | 6 |

- † Kasir hanya bisa membuka transaksinya sendiri. Transaksi milik orang lain menghasilkan 404, bukan 403, agar keberadaan data tidak bocor.
- `/dasbor` dan `/kasir` sudah ada sebagai halaman sementara sejak Tahap 2.

## 10. Antarmuka dan frontend (Askama + htmx)

Antarmuka harus cepat dipakai kasir dengan keyboard, dan tetap jelas bagi pemilik yang membukanya di tablet.

### Umum

- Bahasa Indonesia yang sederhana. Pico CSS untuk tampilan dasar; `app.css` hanya untuk layout kasir, struk, dan indikator loading.
- Nyaman di laptop 1366×768 dan tablet 10 inci posisi mendatar.
- Navigasi atas sesuai peran. Pemilik: Dasbor, Kasir, Transaksi, Produk, Stok, Laporan, Pengguna, Pengaturan. Kasir: Kasir, Transaksi, Produk, Barang Masuk. Nama pengguna dan tombol Keluar ada di kanan.
- Daftar panjang memakai paginasi 50 baris.
- Aksi berisiko (nonaktifkan, batalkan transaksi) meminta konfirmasi lewat `hx-confirm`.

### Layar kasir (`/kasir`)

```text
┌───────────────────────────────┬──────────────────────────────┐
│ [ Cari nama / scan barcode ]  │ KERANJANG                    │
│                               │ Mi instan goreng             │
│ Mi instan goreng  Rp3.500  +  │   [-] 2 [+]   Rp7.000   [x]  │
│ Mi instan kuah    Rp3.200  +  │ Air mineral 600ml            │
│ Air mineral 600ml Rp4.000  +  │   [-] 1 [+]   Rp4.000   [x]  │
│ ...                           │ ──────────────────────────── │
│                               │ Subtotal           Rp11.000  │
│                               │ Diskon            [      0]  │
│                               │ TOTAL              Rp11.000  │
│                               │ Metode (o) Tunai ( ) QRIS ...│
│                               │ Dibayar           [ 20.000]  │
│                               │ [Uang pas] [20rb] [50rb]     │
│                               │ Kembalian           Rp9.000  │
│                               │ [        BAYAR (F9)        ] │
└───────────────────────────────┴──────────────────────────────┘
```

- Kotak cari selalu fokus setelah setiap aksi. Mengetik memicu pencarian langsung (`hx-get="/kasir/cari"`, `hx-trigger="input changed delay:300ms"`). Enter mengirim form ke `POST /kasir/scan`, karena scanner barcode mengetik kode lalu menekan Enter.
- Hasil pencarian menampilkan nama, harga, dan stok. Produk dengan stok 0 tetap tampil, tetapi tombol tambahnya nonaktif.
- Panel ringkasan dihitung ulang lewat `POST /kasir/ringkasan` setiap kali diskon, metode, atau dibayar berubah. Respons yang mengubah keranjang mengirim header `HX-Trigger: keranjang-berubah` agar ringkasan ikut dihitung ulang.
- Field Dibayar dan tombol nominal cepat (Uang pas, 20.000, 50.000, 100.000) hanya tampil untuk metode tunai.
- Pintasan keyboard di `app.js`: F2 fokus ke kotak cari, F9 bayar, Esc mengosongkan kotak cari.

### Struk (`/transaksi/{id}/struk`)

- Halaman terpisah dengan `struk.css`: font monospace kecil, lebar konten 58 atau 80 mm sesuai pengaturan, dan `@page { margin: 0 }`. Ukuran kertas diatur di driver printer.
- Urutan isi: nama toko, alamat, telepon; nomor transaksi, tanggal dan jam, nama kasir; daftar item (nama, jumlah × harga, subtotal); subtotal, diskon, total, metode, dibayar, kembalian; catatan kaki; tanda DIBATALKAN jika batal.
- Tombol Cetak (memanggil `window.print()` dari `app.js`) dan Transaksi Baru disembunyikan saat dicetak (`@media print`).

### Dasbor (`/dasbor`)

- Empat kartu angka hari ini: omzet, jumlah transaksi, rata-rata per transaksi, dan laba kotor.
- Tren omzet 7 hari terakhir sebagai grafik batang dari HTML dan CSS. Lebar batang dihitung di Rust dan dikirim lewat atribut `style`, tanpa library chart.
- Tabel 5 produk terlaris dalam 7 hari terakhir dan daftar stok menipis.

### Prinsip frontend

- Server adalah satu-satunya sumber kebenaran. Data, perhitungan, dan validasi ada di Rust; browser hanya menampilkan HTML dari server.
- htmx hanya dipakai untuk interaksi yang butuh pembaruan sebagian: pencarian langsung, layar kasir, dan aksi per baris (aktif/nonaktif). Form CRUD lain (produk, kategori, pengguna, pengaturan, stok) dan filter riwayat memakai form HTML biasa.
- Form biasa mengikuti pola Post/Redirect/Get: POST yang berhasil dibalas redirect 303 ke halaman daftar dengan `?pesan=`, sedangkan POST yang gagal validasi merender ulang form.
- Setiap potongan HTML ditulis sekali. Halaman penuh menyertakan partial dengan `{% include %}`, dan handler htmx merender partial yang sama, sehingga tampilannya tidak pernah berbeda.
- Sebisa mungkin halaman tetap bisa dipakai tanpa JavaScript; hanya layar kasir yang wajib JavaScript.

### Struktur template

```text
templates/
├── base.html             kerangka: <head>, navigasi, pesan, {% block konten %}
├── error.html            halaman 403, 404, 500
├── komponen/
│   ├── nav.html          navigasi sesuai peran (di-include base.html)
│   ├── pesan.html        pesan sukses atau gagal dari ?pesan=
│   ├── paginasi.html     tautan halaman sebelumnya dan berikutnya
│   └── macros.html       macro field(label, nama, nilai, error) untuk form
└── <fitur>/
    ├── <halaman>.html    halaman penuh: {% extends "base.html" %}
    └── _<potongan>.html  partial untuk htmx, juga di-include halaman penuh
```

- Setiap halaman punya struct Askama dengan field `layout: Layout`. `Layout` berisi judul halaman, pengguna yang login (nama dan peran), menu aktif, dan pesan; `base.html` serta `nav.html` hanya membaca dari `layout`.
- Setiap partial juga punya struct sendiri agar handler htmx bisa merendernya tanpa halaman penuh. Struct halaman memakai nama field yang sama dengan struct partial yang di-include-nya.
- Template menerima data yang siap tampil: waktu sudah dikonversi ke zona toko di Rust (`DateTime<Tz>`), dan uang tetap `i64` yang ditampilkan lewat filter.
- Filter kustom: `rupiah` untuk uang dan `tanggal` untuk format `04/12/2026 08:37`.
- Form yang gagal validasi dirender ulang dengan nilai isian dan peta error per field. Macro `field` menampilkan label, input, dan pesan error; input yang salah diberi `aria-invalid="true"` agar diberi gaya oleh Pico CSS.
- `transaksi/struk.html` tidak memakai `base.html` karena halaman struk berdiri sendiri untuk dicetak.

### Daftar halaman dan template

Partial berada di folder yang sama dengan halamannya.

| Halaman | Template halaman | Partial htmx |
| --- | --- | --- |
| Login | `auth/login.html` |  |
| Ganti password | `akun/password.html` |  |
| Dasbor | `dasbor/index.html` |  |
| Layar kasir | `kasir/layar.html` | `_hasil_cari.html`, `_keranjang.html`, `_ringkasan.html`, `_pesan.html` |
| Struk | `transaksi/struk.html` |  |
| Riwayat dan detail transaksi | `transaksi/daftar.html`, `transaksi/detail.html` |  |
| Produk | `produk/daftar.html`, `produk/form.html` | `_tabel.html`, `_baris.html` |
| Kategori | `kategori/daftar.html` |  |
| Barang masuk dan stok opname | `stok/masuk.html`, `stok/penyesuaian.html` |  |
| Riwayat mutasi dan stok menipis | `stok/mutasi.html`, `stok/menipis.html` |  |
| Laporan penjualan | `laporan/penjualan.html` |  |
| Pengguna | `pengguna/daftar.html`, `pengguna/form.html` | `_baris.html` |
| Pengaturan toko | `pengaturan/form.html` |  |

Halaman barang masuk dan stok opname memilih produk lewat pencarian `?q=`, lalu tautan `?produk_id=` membuka form untuk produk itu, tanpa htmx.

### Pola interaksi htmx

| Interaksi | Atribut htmx | Target dan swap | Respons server |
| --- | --- | --- | --- |
| Cari di daftar produk | input `q` dengan `hx-get="/produk"`, `hx-trigger="input changed delay:300ms, search"`, `hx-push-url="true"` | `#tabel-produk`, `innerHTML` | `produk/_tabel.html` |
| Aktif/nonaktif produk atau pengguna | `<form>` per baris dengan `hx-post` ke `/produk/{id}/aktif` atau `/pengguna/{id}/aktif`, plus `hx-confirm` | `closest tr`, `outerHTML` | `_baris.html` untuk baris itu |
| Cari di layar kasir | input `q` dengan `hx-get="/kasir/cari"`, `hx-trigger="input changed delay:300ms"` | `#hasil-cari`, `innerHTML` | `kasir/_hasil_cari.html` |
| Scan barcode (Enter) | `<form hx-post="/kasir/scan">` di sekeliling kotak cari | bawaan `#hasil-cari`, `innerHTML` | `_hasil_cari.html`; jika barcode cocok, `_keranjang.html` dengan header `HX-Retarget: #keranjang`, `HX-Reswap: outerHTML`, dan `HX-Trigger: keranjang-berubah` |
| Tambah ke keranjang | `<form>` kecil per hasil berisi `produk_id`, `hx-post="/kasir/keranjang"` | `#keranjang`, `outerHTML` | `_keranjang.html` + `HX-Trigger: keranjang-berubah` |
| Ubah jumlah atau hapus item | tombol −, +, dan × dalam `<form>` berisi `jumlah`, `hx-post="/kasir/keranjang/{produk_id}"` | `#keranjang`, `outerHTML` | sama seperti baris di atas |
| Kosongkan keranjang | tombol dengan `hx-post="/kasir/kosongkan"` dan `hx-confirm` | `#keranjang`, `outerHTML` | sama seperti baris di atas |
| Hitung ulang ringkasan | `#ringkasan` dengan `hx-post="/kasir/ringkasan"`, `hx-include="#form-bayar"`, `hx-trigger="load, keranjang-berubah from:body, input delay:300ms from:#form-bayar"` | `#ringkasan`, `innerHTML` | `kasir/_ringkasan.html` |
| Bayar | tombol dengan `hx-post="/kasir/bayar"`, `hx-include="#form-bayar"`, `hx-disabled-elt="this"`, `hx-target="#pesan-kasir"` | berhasil: pindah halaman; gagal: `#pesan-kasir` | berhasil: header `HX-Redirect` ke struk; gagal: `kasir/_pesan.html` |

- Field diskon, metode, dan dibayar ada di `#form-bayar` dan tidak pernah ikut di-swap, agar kursor tidak hilang saat kasir mengetik. `#ringkasan` hanya berisi angka hasil hitungan.
- `_ringkasan.html` menyimpan total di atribut `data-total`, yang dipakai tombol "Uang pas".
- Indikator loading memakai elemen `.htmx-indicator` berisi `<span aria-busy="true">` milik Pico CSS, yang ditampilkan htmx selama request berjalan.

### Tugas `app.js`

`static/app.js` adalah satu-satunya JavaScript buatan sendiri: kecil, dan tanpa library selain htmx.

- Pintasan keyboard di layar kasir: F2 fokus ke kotak cari, F9 menekan tombol Bayar, Esc mengosongkan kotak cari.
- Setelah setiap swap htmx di layar kasir (`htmx:afterSwap`), fokus kembali ke kotak cari; setelah scan berhasil, kotak itu dikosongkan.
- Tombol nominal cepat (`data-nominal`, atau "Uang pas" yang membaca `data-total`) mengisi field Dibayar, lalu memicu event `input` agar ringkasan dihitung ulang.
- Notifikasi singkat (`role="alert"`) muncul saat `htmx:responseError` atau `htmx:sendError`.
- Tombol Cetak di halaman struk memanggil `window.print()`.

### CSS

- Pico CSS 2.x dipakai dengan HTML semantik: `<nav>`, `<main class="container">`, `<article>` untuk kartu, `<table>`, `<form>`, dan `<fieldset role="group">` untuk tombol yang berdampingan.
- `app.css` hanya berisi grid layar kasir (dua kolom di layar 1024 px ke atas, bertumpuk di bawahnya), `.htmx-indicator`, notifikasi, badge, grafik batang dasbor, dan aturan `@media print`.
- `struk.css` khusus untuk halaman struk.

## 11. Strategi pengujian

Setiap aturan di bagian 8 harus punya minimal satu tes otomatis, dan semua tes harus lulus sebelum tahap dinyatakan selesai.

| Jenis | Lokasi | Yang wajib dites |
| --- | --- | --- |
| Unit | `#[cfg(test)]` di modul terkait | `format_rupiah`, `parse_rupiah`, validasi form, hitung total dan kembalian, format nomor transaksi |
| Integrasi service | `tests/` dengan `#[sqlx::test]` (database baru per tes, migrasi otomatis) | checkout berhasil; stok kurang membuat rollback penuh; pembatalan mengembalikan stok dan tidak bisa diulang; invarian stok = Σ mutasi; penyesuaian; angka laporan |
| HTTP | `tests/` memakai `buat_app(state)` dan `oneshot` | tanpa login diarahkan ke `/login`; kasir ke rute pemilik mendapat 403; login salah menampilkan pesan umum; respons htmx berbeda dari halaman penuh |

- Helper bersama ada di `tests/common/mod.rs`: buat pengguna, login dan ambil cookie, serta buat produk dengan stok.
- Tes tidak bergantung pada jam sistem; waktu diberikan sebagai parameter atau disisipkan langsung lewat SQL.
- Disarankan: tes dua checkout bersamaan untuk stok terakhir, dan hanya satu yang boleh berhasil.

## 12. Rencana pengerjaan

Pengerjaan dibagi menjadi sembilan tahap berurutan: Tahap 1–8 membangun aplikasi yang bisa dijalankan dan dites di setiap akhir tahap, dan Tahap 9 menyelesaikan panduan belajar. Kriteria selesai di bawah berlaku bersama pemeriksaan wajib di bagian 2.

### Tahap 1 — Fondasi

Tujuan: kerangka aplikasi berjalan dengan database, template, dan file statis.

Tugas:

1. Di folder proyek, jalankan `git init` dan `cargo init --name kasir-umkm` (edition 2024), lalu buat `.gitignore` berisi `/target` dan `.env`.
2. Tambahkan dependency sesuai bagian 4.
3. Buat `docker-compose.yml` dengan service `db`: image `postgres:17`; user, password, dan database `kasir`; port 5432; volume `data_db` ke `/var/lib/postgresql/data`; healthcheck `pg_isready`.
4. Buat `.env.example` sesuai bagian 6, dan `config.rs` yang membaca serta memvalidasinya.
5. Buat `state.rs`, `error.rs`, `views.rs` (fungsi `render()`), `lib.rs` (`buat_app`), dan `main.rs`: tracing, pool database, `sqlx::migrate!()`, dan server dengan graceful shutdown saat Ctrl+C.
6. Buat migrasi `0001_pengaturan.sql`.
7. Buat `templates/base.html` (layout, navigasi sementara, meta `htmx-config`) dan beranda sementara yang menampilkan `nama_toko` dari database.
8. Unduh htmx 2.x dan Pico CSS 2.x ke `static/vendor/`, buat `app.css` dan `app.js`, lalu layani `/static` dengan `ServeDir`. Jika tidak bisa mengunduh, pakai CDN sementara dan catat di docs/PROGRES.md.
9. Buat `GET /health` yang menjalankan `SELECT 1` dan membalas `OK` (200) atau 503.
10. Buat `util/rupiah.rs` berisi `format_rupiah` dan `parse_rupiah` beserta unit test, lalu daftarkan sebagai filter Askama.
11. Pasang `TraceLayer` untuk mencatat setiap request.
12. Tulis `README.md` singkat, `CLAUDE.md` (ringkasan proyek, perintah penting, konvensi utama, rujukan ke `docs/PERANCANGAN.md`), dan `docs/PROGRES.md`.

Kriteria selesai:

- Setelah `docker compose up -d db` dan `cargo run`, `http://localhost:3000` menampilkan "Toko Saya", `/health` membalas `OK`, dan `/static/vendor/htmx.min.js` bisa diunduh.
- Saat database dimatikan, `/health` membalas 503 tanpa crash.
- `format_rupiah(0)` = `Rp0`, `format_rupiah(1500000)` = `Rp1.500.000`, `format_rupiah(-2500)` = `-Rp2.500`, dan `parse_rupiah("Rp 12.500")` = `Ok(12500)`.

Konsep Rust yang disorot: modul dan visibilitas, struct, `Result` dan `?`, async/await, trait `IntoResponse`, dan `Arc` untuk state bersama.

### Tahap 2 — Pengguna, login, dan hak akses

Tujuan: hanya pengguna terdaftar yang bisa masuk, dan pemilik serta kasir punya akses berbeda.

Tugas:

1. Buat migrasi `0002_pengguna_sesi.sql`, model `Pengguna`, dan enum `Peran`.
2. Buat `services/auth.rs` sesuai bagian 8.6: hash dan verifikasi password, login, sesi, bootstrap pemilik, dan pembersihan sesi kedaluwarsa.
3. Buat extractor `PenggunaLogin` dan `Pemilik` (`FromRequestParts`), termasuk perilakunya untuk request htmx.
4. Pasang middleware cek `Origin`.
5. Buat halaman login, logout, `GET /`, navigasi sesuai peran, halaman ganti password, serta halaman sementara `/dasbor` dan `/kasir`.
6. Buat fitur kelola pengguna untuk pemilik: daftar, tambah (kasir atau pemilik), aktif/nonaktif, dan reset password.
7. Tulis tes untuk seluruh aturan 8.6 dan hak akses rute Tahap 2.

Kriteria selesai:

- Start pertama dengan database kosong membuat akun pemilik dari `.env`; start berikutnya tidak membuatnya lagi.
- Pemilik diarahkan ke `/dasbor`, kasir ke `/kasir`, dan kasir yang membuka `/pengguna` mendapat 403.
- Cookie `sesi` ber-flag `HttpOnly` dan `SameSite=Lax`, dan tabel `sesi` hanya menyimpan hash.
- Menonaktifkan kasir langsung memutus sesinya.

Konsep Rust yang disorot: enum dan `match`, trait dan implementasinya (`FromRequestParts`), `Option`, closure dan `spawn_blocking`, serta ownership saat data dipindahkan ke thread lain.

### Tahap 3 — Kategori dan produk

Tujuan: pemilik bisa mengelola katalog produk, dan stok awal tercatat sebagai mutasi.

Tugas:

1. Buat migrasi `0003_produk_stok.sql`, model `Kategori`, `Produk`, `MutasiStok`, dan enum `JenisMutasi`.
2. Buat `services/stok.rs` dengan fungsi tunggal `ubah_stok` (8.1).
3. Buat `services/produk.rs`: cari (nama atau barcode, kategori, status, paginasi), buat dengan stok awal, ubah tanpa stok, serta aktif/nonaktif. Untuk kategori: tambah, ganti nama, dan hapus; produk dari kategori yang dihapus menjadi "Tanpa kategori".
4. Buat halaman produk: daftar dengan pencarian langsung (htmx) dan form tambah/ubah dengan pesan error per field. Kasir hanya bisa melihat.
5. Buat `scripts/seed_demo.sql`: 5 kategori dan sekitar 25 produk warung bernama generik (misalnya "Mi instan goreng", "Air mineral 600 ml", "Gula pasir 1 kg"), sebagian dengan barcode dan sebagian di bawah stok minimum, beserta mutasi `stok_awal`. Jalankan setelah akun pemilik ada: `docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql`.
6. Tulis tes: validasi form, barcode duplikat menghasilkan pesan ramah, barcode kosong menjadi `NULL`, ubah produk tidak mengubah stok, dan stok awal menghasilkan mutasi.

Kriteria selesai:

- Tambah, ubah, cari, dan nonaktifkan produk serta kelola kategori berjalan di browser.
- Pencarian memperbarui hasil tanpa memuat ulang halaman.
- Seed demo berjalan dan datanya tampil.

Konsep Rust yang disorot: `Vec` dan iterator (`map`, `filter`, `collect`), `String` dibanding `&str`, struct form dengan `Deserialize`, validasi yang mengembalikan `Result<DataBersih, Vec<ErrorField>>`, serta transaksi database dan pinjaman `&mut`.

### Tahap 4 — Manajemen stok

Tujuan: setiap perubahan stok tercatat dan bisa ditelusuri.

Tugas:

1. Buat fitur barang masuk (semua peran): cari produk, jumlah, harga beli baru opsional, dan catatan.
2. Buat fitur penyesuaian atau stok opname (pemilik) sesuai 8.1.
3. Buat riwayat mutasi dengan filter produk, jenis, dan rentang tanggal, yang menampilkan pengguna dan catatan.
4. Buat halaman stok menipis.
5. Tulis tes: invarian stok = Σ mutasi setelah serangkaian operasi campuran, penyesuaian dengan selisih 0 tidak mencatat apa pun, dan stok fisik negatif ditolak.

Kriteria selesai:

- Barang masuk dan stok opname mengubah stok, lalu muncul di riwayat mutasi dengan nama pengguna yang benar.
- Produk di bawah stok minimum muncul di halaman stok menipis.

Konsep Rust yang disorot: `SELECT ... FOR UPDATE` di dalam transaksi, error kustom dengan `thiserror`, konversi error lewat `From`, dan enum yang membawa data.

### Tahap 5 — Layar kasir dan transaksi

Tujuan: kasir bisa menjual barang, mulai dari cari atau scan sampai struk tercetak.

Tugas:

1. Buat migrasi `0004_transaksi.sql`, model `Transaksi` dan `TransaksiItem`, serta enum `MetodeBayar` dan `StatusTransaksi`.
2. Buat `services/keranjang.rs` (8.2) dan `services/transaksi.rs` dengan fungsi `bayar` (8.3), termasuk pembentukan nomor transaksi.
3. Buat layar kasir sesuai bagian 10: pencarian, scan dengan Enter, keranjang, ringkasan, tombol nominal cepat, dan pintasan keyboard.
4. Buat halaman struk dengan `struk.css`, dan halaman pengaturan toko untuk pemilik.
5. Tulis tes: checkout berhasil (stok berkurang, mutasi `penjualan` tercatat, keranjang kosong); stok kurang membuat tidak ada transaksi dan stok tetap utuh; diskon melebihi subtotal ditolak; pembayaran tunai yang kurang ditolak; non-tunai menghasilkan kembalian 0; produk nonaktif di keranjang ditolak.

Kriteria selesai:

- Alur lengkap berjalan di browser: cari atau scan, keranjang, bayar, struk, lalu cetak.
- Nomor transaksi berformat `TRX-YYYYMMDD-NNNNNN` dengan tanggal di zona waktu toko.
- Klik ganda pada Bayar tidak membuat dua transaksi.

Konsep Rust yang disorot: transaksi database yang otomatis di-rollback saat di-drop, `checked_add` dan `checked_mul`, lifetime pada fungsi yang meminjam koneksi, dan `impl Trait`.

### Tahap 6 — Riwayat, pembatalan, dan laporan

Tujuan: pemilik bisa mengaudit transaksi dan memahami kinerja toko.

Tugas:

1. Buat riwayat transaksi dengan filter tanggal, kasir, status, dan paginasi, serta halaman detail transaksi.
2. Buat pembatalan sesuai 8.4, dengan `hx-confirm` dan isian alasan.
3. Buat `services/laporan.rs`: ringkasan harian, tren 7 hari, produk terlaris, rincian per kategori dan metode bayar, serta data CSV, semuanya sesuai 8.5.
4. Ganti halaman sementara `/dasbor` dengan dasbor sesuai bagian 10, lalu buat halaman laporan periode dengan pilihan rentang tanggal dan tombol ekspor CSV.
5. Tulis tes dengan data terkendali: 4 transaksi di 2 hari, salah satunya pukul 00.30 WIB dan satu lagi dibatalkan. Periksa omzet, laba kotor, jumlah transaksi, produk terlaris, dan pengelompokan per hari.

Kriteria selesai:

- Angka di dasbor dan laporan cocok dengan perhitungan manual atas data seed.
- Transaksi yang dibatalkan tidak dihitung, dan stoknya kembali.
- File CSV terbuka rapi per kolom di Excel berbahasa Indonesia.

Konsep Rust yang disorot: agregasi dengan iterator dibanding dengan SQL, `HashMap` dan `BTreeMap`, trait `Display`, dan generic sederhana.

### Tahap 7 — Pengerasan kualitas dan keamanan

Tujuan: aplikasi tahan terhadap kesalahan dan penyalahgunaan yang umum.

Tugas:

1. Pasang header keamanan di semua respons lewat `tower-http`:
   - `Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; form-action 'self'`
   - `X-Content-Type-Options: nosniff`
   - `Referrer-Policy: same-origin`
2. Batasi login gagal: maksimal 5 kali per username dalam 15 menit, disimpan di memori (`AppState`), dengan pesan "Terlalu banyak percobaan, coba lagi nanti".
3. Buat halaman error ramah untuk 403, 404, dan 500, serta penanganan `htmx:responseError` di `app.js`.
4. Tulis tes matriks hak akses: setiap rute di bagian 9 diuji sebagai tamu, kasir, dan pemilik.
5. Pasang batas ukuran body request 64 KB dan timeout request 30 detik.
6. Tinjau seluruh kode: hapus `unwrap` yang tersisa, rapikan duplikasi, dan pastikan log tidak memuat data sensitif.

Kriteria selesai:

- Tes matriks hak akses lulus.
- Header keamanan terlihat lewat `curl -I http://localhost:3000/login`.
- Tidak ada pelanggaran CSP di console browser pada semua halaman.

Konsep Rust yang disorot: `Arc` dengan `Mutex` atau `RwLock`, middleware sebagai `Layer` dan `Service` (tower), dan tes berbasis tabel.

### Tahap 8 — Rilis dan deploy

Tujuan: aplikasi berjalan di server sungguhan dengan HTTPS, CI, dan backup.

Tugas:

1. Buat `Dockerfile` multi-stage: build dengan image Rust resmi, lalu jalankan di Debian slim dengan versi Debian yang sama (misalnya keduanya `bookworm`) sebagai pengguna non-root. Salin binary dan folder `static/`; template sudah tertanam di binary.
2. Buat `docker-compose.prod.yml` berisi service `app`, `db` (volume persisten, port tidak dibuka ke publik), dan `caddy` (reverse proxy dengan HTTPS otomatis lewat `Caddyfile`, port 80 dan 443). Semua service memakai `restart: unless-stopped`, dan `app` menunggu `db` sehat.
3. Buat `.github/workflows/ci.yml`: pada push dan pull request, jalankan pemeriksaan wajib (bagian 2) dengan service container PostgreSQL 17 dan cache dependency.
4. Buat `scripts/backup.sh`: `pg_dump` terkompresi bertanggal yang menyimpan 14 hari terakhir, beserta contoh jadwal cron harian.
5. Tulis `docs/DEPLOY.md`: menyiapkan VPS Ubuntu, memasang Docker, mengarahkan domain (DNS A record), mengisi `.env` produksi (`COOKIE_SECURE=true`, `BASE_URL=https://<domain>`, password kuat), menjalankan aplikasi, menguji backup dan restore, memperbarui versi, dan melihat log.
6. Perbarui `README.md`: daftar fitur, cara menjalankan lokal, dan cara deploy.

Kriteria selesai:

- `docker compose -f docker-compose.prod.yml up --build` berjalan di lokal, dengan Caddy melayani `localhost`.
- CI lulus di GitHub.
- Restore dari file backup terbukti mengembalikan data.

Konsep Rust yang disorot: build release dan `[profile.release]`, kompilasi di dalam container, dan konfigurasi lewat environment.

### Tahap 9 — Panduan belajar

Tujuan: panduan di `docs/panduan/` lengkap sesuai bagian 13, sehingga pemilik proyek bisa belajar Rust lalu membangun ulang proyek ini sendiri.

Tugas:

1. Buat proyek `latihan-rust/` sesuai bagian 13.
2. Tulis bab A1–A12, beserta contohnya di `latihan-rust/examples/` dan latihannya di `src/latihan/` serta `src/solusi/`.
3. Tinjau ulang bab B1–B8 yang ditulis di akhir setiap tahap: pastikan rujukan file dan potongan kodenya sesuai dengan tag masing-masing, lalu tambahkan tautan ke bab Bagian A.
4. Tulis `README.md` panduan, `C01-langkah-lanjut.md`, dan `glosarium.md`.
5. Tambahkan job CI yang menjalankan `cargo build --examples` dan `cargo test --features solusi` di `latihan-rust/`.
6. Perbarui `README.md` proyek dengan tautan ke panduan, lalu tulis laporan akhir (bagian 2).

Kriteria selesai:

- Semua file di tabel bagian 13 ada, dan setiap tautan antarbab berfungsi.
- Di `latihan-rust/`, `cargo build --examples` dan `cargo test --features solusi` lulus, sedangkan `cargo test` tanpa fitur hanya gagal karena `todo!()`.
- Tag `tahap-1` sampai `tahap-9` ada di repo, dan setiap bab Bagian B menyebut tag tahapnya.

## 13. Panduan belajar

Panduan di `docs/panduan/` mengajak pemilik proyek belajar Rust dari nol, lalu membangun ulang proyek ini tahap demi tahap. Bab Bagian B ditulis di akhir setiap tahap selagi kodenya masih segar; Bagian A, Bagian C, glosarium, dan latihan diselesaikan di Tahap 9.

### Isi panduan

| Bab | File | Isi |
| --- | --- | --- |
| Pengantar | `README.md` | daftar isi, prasyarat, dua cara mengikuti panduan, cara memakai tag Git |
| A1 | `A01-persiapan.md` | rustup, cargo, VS Code dengan rust-analyzer, `cargo new`/`run`/`check`/`fmt`/`clippy`, cara membaca pesan error compiler |
| A2 | `A02-variabel-dan-tipe.md` | `let`, `mut`, shadowing, tipe angka, `bool`, `char`, tuple, array, konstanta, overflow dan `checked_add` |
| A3 | `A03-fungsi-dan-alur.md` | fungsi, ekspresi dan statement, `if`, `loop`, `while`, `for`, `match` dasar |
| A4 | `A04-ownership.md` | ownership, move, `clone`, borrowing `&` dan `&mut`, slice, `String` dan `&str` |
| A5 | `A05-struct-dan-enum.md` | struct, `impl` dan method, enum yang membawa data, `match`, `Option` |
| A6 | `A06-error.md` | `Result`, operator `?`, alasan menghindari `unwrap`, error kustom dengan `thiserror`, `panic!` |
| A7 | `A07-koleksi-dan-iterator.md` | `Vec`, `HashMap`, closure, iterator (`map`, `filter`, `sum`, `collect`) |
| A8 | `A08-trait-dan-generic.md` | trait, `impl Trait`, `derive`, `Display`, generic sederhana |
| A9 | `A09-modul-dan-crate.md` | `mod`, `pub`, `use`, `Cargo.toml`, crates.io, docs.rs |
| A10 | `A10-lifetime.md` | alasan lifetime ada, anotasi sederhana, `'static` |
| A11 | `A11-async-dan-konkurensi.md` | `async`/`await`, tokio, `spawn`, `spawn_blocking`, `Arc`, `Mutex` |
| A12 | `A12-tes.md` | `#[test]`, `assert_eq!`, `cargo test`, tes integrasi di `tests/` |
| B1–B8 | `B01-fondasi.md` sampai `B08-rilis.md` | satu bab untuk setiap Tahap 1–8 |
| C1 | `C01-langkah-lanjut.md` | rangkuman, ide pengembangan dari bagian 14, sumber belajar resmi |
| Glosarium | `glosarium.md` | istilah teknis dengan penjelasan singkat dalam Bahasa Indonesia |

Nama file Bagian B mengikuti tahapnya: `B01-fondasi`, `B02-login`, `B03-produk`, `B04-stok`, `B05-kasir`, `B06-laporan`, `B07-keamanan`, dan `B08-rilis`.

### Format bab Bagian A

- Tujuan bab dalam 2–3 kalimat.
- Penjelasan konsep dengan contoh kecil yang bisa dijalankan, ditambah analogi sehari-hari bila membantu.
- Bagian "Di proyek kasir" yang menunjukkan di mana konsep itu dipakai, dengan rujukan file.
- 2–3 latihan dengan tes otomatis di `latihan-rust/`.
- Ringkasan berupa poin-poin singkat.

### Format bab Bagian B

- Hasil akhir tahap itu dan cara mencobanya.
- Konsep Rust yang dipakai, dengan tautan ke bab Bagian A.
- Langkah membangun ulang secara berurutan: file yang dibuat, potongan kode penting beserta penjelasannya, dan alasan desainnya.
- Kesalahan umum, termasuk pesan error compiler yang mungkin muncul dan cara memperbaikinya.
- Satu latihan pengembangan kecil, dengan petunjuk dan tes untuk memeriksanya.
- Titik periksa: `git diff tahap-(N-1) tahap-N` untuk melihat semua perubahan di tahap itu.

### Proyek latihan (`latihan-rust/`)

- Proyek Cargo terpisah di root repo, bukan bagian dari aplikasi, dengan `[workspace]` kosong di `Cargo.toml`-nya. Dependency-nya hanya `thiserror` dan `tokio`.
- Satu modul per bab Bagian A (misalnya `src/latihan/a04.rs`) berisi fungsi bertanda `todo!()` beserta tesnya. `cargo test` gagal sampai latihan dikerjakan, dan `cargo test a04` menjalankan latihan satu bab saja.
- Jawaban ada di `src/solusi/` dan aktif dengan fitur `solusi`. `cargo test --features solusi` harus lulus dan juga dijalankan oleh CI.
- Contoh kode di Bagian A disalin dari `latihan-rust/examples/` yang lulus `cargo build --examples`, sehingga tidak ada contoh yang gagal dikompilasi.

### Gaya penulisan

- Bahasa Indonesia sederhana dengan kalimat pendek, untuk pembaca yang baru mengenal Rust.
- Istilah teknis Inggris dipakai apa adanya, dijelaskan saat pertama muncul, dan dicatat di glosarium.
- Setiap potongan kode menyebut path file-nya. Kode di Bagian B diambil dari kode asli pada tag tahap itu, bukan ditulis ulang.
- Utamakan penjelasan *mengapa*. Jangan menyalin file panjang utuh; cukup bagian penting dan rujukan ke file-nya.

Panduan bisa diikuti dengan dua cara: membaca kode jadi per tag (`git checkout tahap-3`), atau membangun ulang dari folder kosong sambil membandingkan hasilnya dengan tag.

## 14. Pengembangan lanjutan

Setelah MVP selesai, fitur berikut bisa dikerjakan dengan pola tahap yang sama, kira-kira urut dari yang paling bermanfaat.

- **API JSON** (`/api/v1/...`) dengan token, untuk aplikasi Android atau integrasi lain, memakai ulang lapisan `services`.
- **Kasbon pelanggan**: catatan utang pelanggan dan pelunasannya, yang sangat umum di warung.
- **Shift kasir**: buka dan tutup kas, serta rekap setoran per shift.
- **Pembelian ke supplier**: data supplier, purchase order, dan barang masuk dari PO.
- **Retur dan pembatalan sebagian.**
- **Pajak (PPN) dan diskon per item.**
- **Cetak langsung ke printer thermal (ESC/POS)** dan laci uang, lewat aplikasi pendamping atau Tauri.
- **Mode offline** dengan aplikasi desktop Tauri dan SQLite yang menyinkronkan data ke server.
- **Multi-cabang.**
- **Pencarian lebih cepat** dengan ekstensi PostgreSQL `pg_trgm`.
- **Pembayaran QRIS dinamis** lewat payment gateway.
- **Frontend Leptos** sebagai latihan Rust lanjutan.
