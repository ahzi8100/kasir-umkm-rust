# C1 — Langkah lanjut

Selamat, Anda sudah sampai di akhir panduan. Bab ini merangkum apa yang sudah
dipelajari, menunjukkan cara mengerjakan fitur baru dengan pola yang sama, dan
memberi daftar sumber belajar resmi untuk melangkah lebih jauh.

## Rangkuman

### Yang sudah dibangun

| Tahap | Hasil |
| --- | --- |
| 1 | server axum, koneksi PostgreSQL, migrasi, template Askama, file statis |
| 2 | login dengan argon2, sesi di database, peran pemilik dan kasir, CSRF |
| 3 | kategori dan produk, pencarian dan paginasi dengan htmx |
| 4 | barang masuk, stok opname, riwayat mutasi, stok menipis |
| 5 | layar kasir, keranjang, pembayaran dalam satu transaksi database, struk |
| 6 | riwayat transaksi, pembatalan, dasbor, laporan, ekspor CSV |
| 7 | header keamanan, pembatas login, batas body dan timeout, matriks akses |
| 8 | Dockerfile, Caddy dengan HTTPS otomatis, CI, backup dan restore |

### Konsep Rust dan tempat terpentingnya

| Konsep | Bab | Contoh terbaik di proyek |
| --- | --- | --- |
| uang `i64` dan `checked_*` | [A2](A02-variabel-dan-tipe.md) | `hitung_pembayaran` di `src/services/transaksi.rs` |
| ownership dan borrowing | [A4](A04-ownership.md) | `ubah_stok(tx: &mut Transaction<...>)` di `src/services/stok.rs` |
| enum yang membawa data | [A5](A05-struct-dan-enum.md) | `HasilPenyesuaian` di `src/services/stok.rs` |
| `Result` dan `?` | [A6](A06-error.md) | `AppError` di `src/error.rs` |
| iterator | [A7](A07-koleksi-dan-iterator.md) | `per_hari` dan `per_kategori` di `src/services/laporan.rs` |
| trait | [A8](A08-trait-dan-generic.md) | `FromRequestParts` untuk `PenggunaLogin` di `src/auth/mod.rs` |
| modul dan lapisan | [A9](A09-modul-dan-crate.md) | `routes/` → `services/` → database |
| `'static` sebagai pagar | [A10](A10-lifetime.md) | teks SQL di semua `src/services/*.rs` |
| `Arc`, `Mutex`, `spawn_blocking` | [A11](A11-async-dan-konkurensi.md) | `src/services/batas_login.rs` dan `src/services/auth.rs` |
| tes | [A12](A12-tes.md) | `tests/akses.rs` dan `tests/transaksi.rs` |
| transaksi database dan `FOR UPDATE` | [A13](A13-dasar-web.md) | `bayar` di `src/services/transaksi.rs` |

Beberapa prinsip desain yang patut dibawa ke proyek berikutnya:

- **Biarkan compiler bekerja untuk Anda.** Enum dan `match` yang lengkap
  membuat keadaan mustahil tidak bisa ditulis.
- **Satu pintu untuk perubahan penting.** Stok hanya berubah lewat `ubah_stok`,
  jadi setiap perubahan pasti tercatat.
- **Database adalah penjaga terakhir.** `CHECK (stok >= 0)`, `UNIQUE`, dan
  `FOR UPDATE` tetap berlaku walaupun kode aplikasi lalai.
- **Waktu sebagai parameter.** Fungsi yang menerima "sekarang" mudah dites.
- **Tes yang membuktikan aturan, bukan sekadar menjalankan kode.** Tes balapan
  pembayaran dan matriks akses menangkap bug yang tidak terlihat saat dicoba
  manual.

## Mengerjakan fitur baru

Gunakan pola yang sama dengan Tahap 1–8:

1. **Rancang.** Tulis aturan bisnisnya dalam beberapa kalimat, lalu rute, peran
   yang boleh mengakses, dan tabel yang dibutuhkan. Tambahkan ke
   `docs/PERANCANGAN.md`.
2. **Migrasi baru.** Buat `migrations/0005_nama_fitur.sql`. Jangan pernah
   mengubah migrasi yang sudah dijalankan.
3. **Model** di `src/models/`: struct dengan `sqlx::FromRow`, enum dengan
   `Display` dan `FromStr` jika ada kolom status.
4. **Service** di `src/services/`: logika dan SQL, beserta tes `#[sqlx::test]`.
   Tulis tesnya bersamaan dengan kodenya.
5. **Route dan template** di `src/routes/` dan `templates/`. Periksa hak akses
   dengan extractor `PenggunaLogin` atau `Pemilik`.
6. **Matriks akses.** Tambahkan rute baru ke tabel di `tests/akses.rs`.
7. **Tiga pemeriksaan wajib**: `cargo fmt --all -- --check`,
   `cargo clippy --all-targets -- -D warnings`, `cargo test`.
8. **Catat** di `docs/PROGRES.md`, commit, dan beri tag.

## Ide pengembangan

Urutannya kira-kira dari yang paling bermanfaat untuk toko kecil. Setiap ide
diberi petunjuk titik awal.

- **API JSON** (`/api/v1/...`) dengan token, untuk aplikasi Android atau
  integrasi lain. Lapisan `services` dipakai ulang apa adanya; yang baru adalah
  handler yang mengembalikan `axum::Json` dan extractor yang membaca header
  `Authorization`. Simpan hash token, bukan tokennya, seperti sesi di Tahap 2.
- **Kasbon pelanggan.** Tabel `pelanggan` dan `kasbon` (utang dan pelunasan).
  Metode bayar baru `Kasbon` di enum `MetodeBayar`; compiler akan menunjuk
  setiap `match` yang perlu diperbarui.
- **Shift kasir.** Tabel `shift` dengan kas awal, kas akhir, dan waktu buka dan
  tutup. Transaksi mencatat `shift_id`. Laporan setoran: total tunai per shift
  dibandingkan kas yang disetor.
- **Pembelian ke supplier.** Tabel `supplier`, `pembelian`, dan
  `pembelian_item`. Barang masuk dari pembelian memanggil `ubah_stok` dengan
  jenis mutasi baru, sehingga riwayat stok tetap lengkap.
- **Retur dan pembatalan sebagian.** Mirip pembatalan di Tahap 6, tetapi per
  item. Perlu tabel `retur` dan aturan apakah laba dihitung ulang.
- **PPN dan diskon per item.** Kolom baru di `transaksi_item`.
  `hitung_pembayaran` adalah fungsi murni, jadi aturan baru bisa diuji dengan
  unit test sebelum menyentuh database.
- **Cetak langsung ke printer thermal (ESC/POS)** dan laci uang, lewat aplikasi
  pendamping kecil atau Tauri. Browser tidak bisa mengirim perintah ESC/POS
  langsung.
- **Mode offline** dengan aplikasi desktop Tauri dan SQLite yang menyinkronkan
  data ke server. Proyek besar: perlu memikirkan konflik data dan nomor
  transaksi yang unik di banyak perangkat.
- **Multi-cabang.** Kolom `cabang_id` di produk, stok, dan transaksi, serta
  hak akses per cabang. Matriks akses di `tests/akses.rs` perlu dimensi baru.
- **Pencarian lebih cepat** dengan ekstensi PostgreSQL `pg_trgm` dan indeks
  GIN, agar `ILIKE '%teks%'` tetap cepat saat produk ribuan.
- **Pembayaran QRIS dinamis** lewat payment gateway. Perlu webhook untuk
  menerima konfirmasi pembayaran; verifikasi tanda tangannya, dan jangan
  percaya data yang dikirim browser.
- **Frontend Leptos** sebagai latihan Rust lanjutan: UI ditulis dalam Rust dan
  dikompilasi ke WebAssembly.

## Sumber belajar resmi

Dasar Rust:

- [The Rust Programming Language](https://doc.rust-lang.org/book/) ("the
  book"): buku resmi, gratis, dan paling lengkap untuk pemula.
- [Rust by Example](https://doc.rust-lang.org/rust-by-example/): konsep yang
  sama lewat contoh singkat.
- [Rustlings](https://github.com/rust-lang/rustlings): latihan kecil di
  terminal, cocok sebagai lanjutan `latihan-rust/`.
- [Dokumentasi pustaka standar](https://doc.rust-lang.org/std/): rujukan
  `Vec`, `Option`, `String`, dan lainnya.
- [Indeks kode error compiler](https://doc.rust-lang.org/error_codes/):
  penjelasan setiap `E0xxx`, sama dengan `rustc --explain`.
- [Daftar lint Clippy](https://rust-lang.github.io/rust-clippy/): penjelasan
  setiap peringatan `cargo clippy`.

Async dan ekosistem web:

- [Tutorial Tokio](https://tokio.rs/tokio/tutorial): async dari dasar sampai
  konkurensi.
- [Asynchronous Programming in Rust](https://rust-lang.github.io/async-book/):
  buku async resmi.
- Dokumentasi crate di docs.rs: [axum](https://docs.rs/axum),
  [sqlx](https://docs.rs/sqlx), [askama](https://docs.rs/askama),
  [tower-http](https://docs.rs/tower-http).
- [Dokumentasi htmx](https://htmx.org/docs/) dan
  [PostgreSQL 17](https://www.postgresql.org/docs/17/).

Kebiasaan yang membantu:

- Baca kode crate yang Anda pakai. Di VS Code, F12 pada nama fungsi membuka
  kodenya.
- Saat terjebak error compiler, baca bagian `help:` lebih dulu, lalu
  `rustc --explain`.
- Tulis tes dulu untuk bug yang Anda temukan, baru perbaiki kodenya.
