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

## Tahap 2 — Pengguna, login, dan hak akses

**Status:** selesai · tag `tahap-2`

**Yang dibangun**

- Migrasi `0002_pengguna_sesi.sql`; model `Pengguna`, `PenggunaLogin`, enum `Peran`
  (`src/models/pengguna.rs`), dipetakan dari kolom `TEXT` lewat
  `#[sqlx(try_from = "String")]`.
- `src/services/auth.rs`: hash/verifikasi argon2 di `spawn_blocking`, token sesi
  32 byte (hex di cookie, SHA-256 di database), login dengan hash tiruan untuk
  username yang tidak ada, logout, ganti password (menghapus sesi lain), bootstrap
  pemilik, pembersihan sesi kedaluwarsa.
- `src/services/pengguna.rs`: daftar, tambah, aktif/nonaktif (tidak bisa
  menonaktifkan diri sendiri, minimal satu pemilik aktif, sesi target dihapus),
  reset password (sesi target dihapus).
- `src/auth/mod.rs`: extractor `PenggunaLogin` dan `Pemilik` (`FromRequestParts`
  tanpa `async_trait`), helper cookie, middleware `cek_origin`.
- `src/util/validasi.rs`: `ErrorField`, `ErrorForm`, dan validator umum.
- Rute: `/login`, `/logout`, `/`, `/akun/password`, `/dasbor` (sementara),
  `/kasir` (sementara), `/pengguna`, `/pengguna/baru`, `/pengguna/{id}/aktif`,
  `/pengguna/{id}/reset-password`.
- Template: `auth/login.html`, `akun/password.html`, `dasbor/index.html`,
  `kasir/layar.html`, `pengguna/daftar.html`, `pengguna/form.html`,
  `pengguna/_baris.html`, `komponen/macros.html` (macro `field`), navigasi sesuai peran.
- `main.rs`: bootstrap pemilik saat startup dan tugas latar pembersihan sesi
  setiap jam.

**Cara mencoba**

1. Pastikan `.env` berisi `PEMILIK_USERNAME` dan `PEMILIK_PASSWORD`, lalu `cargo run`.
   Log menampilkan peringatan "akun pemilik pertama dibuat". Jalankan ulang: peringatan
   itu tidak muncul lagi.
2. Buka `http://localhost:3000` → diarahkan ke `/login`. Masuk sebagai pemilik →
   diarahkan ke `/dasbor`.
3. Menu **Pengguna** → **Tambah pengguna** → buat kasir. Coba isian salah (username
   pendek, password 5 karakter) untuk melihat pesan per field.
4. Di browser lain (atau jendela privat), login sebagai kasir → diarahkan ke `/kasir`.
   Buka `http://localhost:3000/pengguna` → 403.
5. Sebagai pemilik, klik **Nonaktifkan** pada kasir (muncul konfirmasi). Refresh
   jendela kasir → kembali ke halaman login.
6. Klik nama Anda di kanan atas untuk mengganti password.

**Tes:** `tests/auth.rs` (bootstrap, cookie aman, hanya hash disimpan, pesan login
umum termasuk akun nonaktif, sesi kedaluwarsa, pengguna nonaktif, logout, ganti
password, pembersihan sesi, tamu → `/login` termasuk `HX-Redirect`, redirect per
peran, kasir → 403, cek Origin) dan `tests/pengguna.rs` (tambah, error per field,
username duplikat, nonaktifkan memutus sesi, partial htmx, tidak bisa menonaktifkan
diri, minimal satu pemilik aktif, reset password).

**Keputusan di luar dokumen**

- Dependency `argon2` dan `axum-extra` (fitur `cookie`) ditambahkan di tahap ini
  (lihat catatan Tahap 1).
- `[profile.dev.package.argon2]` dan `blake2` diberi `opt-level = 3` agar hashing
  di build debug dan tes tidak lambat (tanpa ini satu hash bisa >1 detik).
- Service tambahan `src/services/pengguna.rs` untuk kelola akun (bagian 5 hanya
  menyebut `auth`); logika password dan sesi tetap di `services/auth.rs`.
- Cookie sesi tanpa `Max-Age` (hilang saat browser ditutup); masa berlaku
  sebenarnya dijaga kolom `kedaluwarsa_pada`. `axum-extra` tidak mengekspor tipe
  durasi `time` yang dibutuhkan `Max-Age`, dan menambah crate `time` tidak sepadan.
- Username dari form otomatis diubah ke huruf kecil (login juga), lalu divalidasi
  `[a-z0-9_.]{3,32}`. Password dibatasi 8–128 karakter.
- Form aktif/nonaktif mengirim nilai tujuan (`aktif=true/false`), bukan "toggle",
  supaya klik ganda tidak membalik status dua kali.
- Form yang gagal validasi dirender ulang dengan status 422.
- Reset password yang gagal validasi merender ulang daftar pengguna dengan pesan
  di atas halaman (form reset berada di dalam baris tabel).
- Askama 0.16 mewajibkan `{% endcall %}` setelah setiap `{% call %}`.
- Navigasi hanya menampilkan menu yang halamannya sudah ada di tahap ini; menu
  lain ditambahkan di tahap yang membangunnya.

## Tahap 3 — Kategori dan produk

**Status:** selesai · tag `tahap-3`

**Yang dibangun**

- Migrasi `0003_produk_stok.sql`; model `Kategori`, `Produk` (`src/models/produk.rs`),
  `JenisMutasi` dan `MutasiStok` (`src/models/stok.rs`), serta `Halaman<T>`,
  `BARIS_PER_HALAMAN`, `MAKS_HARGA`, `MAKS_STOK` (`src/models/mod.rs`).
- `src/services/stok.rs`: `ubah_stok(tx, produk_id, jumlah, jenis, transaksi_id,
  pengguna_id, catatan)` dengan update bersyarat dan pencatatan mutasi; satu-satunya
  kode yang mengubah `produk.stok`.
- `src/services/produk.rs`: cari (nama/barcode dengan `ILIKE` yang di-escape,
  kategori, status, paginasi 50), ambil, buat dengan stok awal (mutasi `stok_awal`
  jika > 0), ubah tanpa stok, aktif/nonaktif, serta tambah/ganti nama/hapus kategori.
  Pelanggaran `UNIQUE`/foreign key diterjemahkan menjadi pesan ramah.
- Rute `/produk`, `/produk/baru`, `/produk/{id}/ubah`, `/produk/{id}`,
  `/produk/{id}/aktif`, `/kategori`, `/kategori/{id}`, `/kategori/{id}/hapus`.
- Template `produk/daftar.html`, `produk/_tabel.html`, `produk/_baris.html`,
  `produk/form.html`, `kategori/daftar.html`, `komponen/paginasi.html`.
- Helper `views::arahkan` (HX-Redirect atau 303), `views::Paginasi`, `nomor_halaman`.
- `scripts/seed_demo.sql`: 5 kategori dan 25 produk generik (sebagian berbarcode,
  5 di bawah stok minimum) dengan mutasi `stok_awal`; menolak berjalan jika belum
  ada pemilik atau produk sudah ada.

**Cara mencoba**

```bash
cargo run      # sekali, agar migrasi 0003 dan akun pemilik ada
docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
```

1. Login sebagai pemilik → menu **Produk**: 25 produk tampil, 5 bertanda "menipis".
2. Ketik "mi" di kotak cari: tabel berubah tanpa memuat ulang halaman, URL ikut berubah.
3. **Tambah produk**: coba barcode `8990000000011` (sudah dipakai) → pesan
   "Barcode sudah dipakai produk lain" di bawah field, isian lain tetap ada.
4. **Ubah** sebuah produk: tidak ada field stok; stok tetap sama setelah disimpan.
5. **Nonaktifkan** produk (konfirmasi muncul) → baris berubah di tempat.
6. **Kelola kategori**: tambah, ganti nama, hapus (produk menjadi "Tanpa kategori").
7. Login sebagai kasir: daftar produk tampil tanpa tombol kelola dan tanpa harga beli.

**Tes:** `tests/produk.rs` (mutasi stok awal, stok awal 0, barcode dipangkas dan
kosong → `NULL`, barcode duplikat ramah, ubah produk tidak mengubah stok, `ubah_stok`
menolak stok negatif dan jumlah 0, hapus kategori, kategori unik, filter pencarian,
paginasi, partial htmx dan header `Vary`, hak akses kasir, nonaktif lewat htmx, error
per field) serta unit test validasi form produk, `pola_ilike`, `normalisasi_barcode`,
`Halaman`, dan `Paginasi`.

**Keputusan di luar dokumen**

- Kasir tidak melihat kolom harga beli (modal) di daftar produk.
- Filter status bawaan daftar produk adalah "Aktif"; produk nonaktif tampil lewat
  filter "Nonaktif" atau "Semua".
- Query produk memakai `SELECT p.*, k.nama AS nama_kategori ...`; `FromRow`
  mencocokkan kolom menurut nama, jadi daftar kolom tidak perlu diulang.
- Filter opsional ditulis dengan pola `($1::text IS NULL OR ...)` agar SQL tetap
  statis (sqlx 0.9 mewajibkan teks SQL `&'static str` kecuali ditandai
  `AssertSqlSafe`).
- Batas input: harga ≤ Rp1.000.000.000 dan stok/jumlah ≤ 1.000.000, supaya
  perkalian harga × jumlah jauh dari batas `i64`.
- Respons `GET /produk` diberi header `Vary: HX-Request`.
- Hapus kategori memakai `hx-confirm`; handler membalas `HX-Redirect` untuk htmx
  atau 303 untuk form biasa (`views::arahkan`).
- `Pesan.teks` menjadi `String` agar pesan gagal bisa memuat alasan validasi.

## Tahap 4 — Manajemen stok

**Status:** selesai · tag `tahap-4`

**Yang dibangun**

- `src/services/stok.rs`: `barang_masuk` (opsional memperbarui harga beli, dalam
  satu transaksi dengan mutasi), `sesuaikan_stok` (stok opname dengan
  `SELECT ... FOR UPDATE`, selisih 0 tidak mencatat apa pun, hasil berupa enum
  `HasilPenyesuaian`), `riwayat_mutasi` (filter produk, jenis, rentang waktu UTC,
  paginasi 50), dan `produk_menipis`.
- `src/util/waktu.rs`: `hari_ini`, `awal_bulan`, `parse_tanggal`, `awal_hari_utc`,
  `rentang_utc` (tanggal lokal toko → batas UTC, akhir eksklusif),
  `format_tanggal_saja`.
- `Produk::kekurangan()`.
- Rute `/stok/masuk` (semua peran), `/stok/penyesuaian` dan `/stok/mutasi`
  (pemilik), `/stok/menipis` (semua peran).
- Template `stok/masuk.html`, `stok/penyesuaian.html`, `stok/_cari_produk.html`,
  `stok/mutasi.html`, `stok/menipis.html`; menu **Stok** (dropdown untuk pemilik,
  tautan **Barang Masuk** untuk kasir); tombol **Riwayat** di baris produk.

**Cara mencoba**

1. Pemilik → **Stok → Barang masuk** → cari "gula" → **Pilih** → isi jumlah 12,
   harga beli baru 16.500 → simpan. Stok bertambah dan harga beli berubah.
2. **Stok → Stok opname** → pilih produk yang sama → isi stok fisik lebih kecil
   dari stok sistem dan alasan → simpan. Isi lagi dengan angka yang sama → pesan
   "Stok fisik sama dengan stok sistem; tidak ada perubahan."
3. **Stok → Riwayat mutasi**: tampil stok awal, masuk, dan penyesuaian beserta nama
   pengguna. Klik nama produk untuk menyaring per produk; coba filter tanggal.
4. **Stok → Stok menipis**: produk di bawah minimum, dengan tombol **Catat barang
   masuk**.
5. Login sebagai kasir: bisa mencatat barang masuk dan melihat stok menipis, tetapi
   `/stok/penyesuaian` dan `/stok/mutasi` menampilkan 403.

**Tes:** `tests/stok.rs` (invarian stok = Σ mutasi dan `stok_setelah` berjalan
setelah operasi campuran, penyesuaian selisih 0, stok fisik negatif dan alasan
kosong ditolak, barang masuk jumlah 0 ditolak dan harga beli opsional, nama
pengguna di riwayat, filter tanggal mutasi per zona WIB, stok menipis hanya produk
aktif, hak akses semua halaman stok) dan unit test `util::waktu`.

**Keputusan di luar dokumen**

- Pemilihan produk di halaman barang masuk dan stok opname memakai pencarian
  `?q=` biasa lalu tautan `?produk_id=`, tanpa htmx. Lebih sederhana dan tetap
  nyaman di layar kecil.
- Kasir boleh membuka **Stok menipis** (dokumen hanya menyebut "semua peran" untuk
  barang masuk); daftar ini membantu kasir tahu barang apa yang perlu dipesan.
- Kasir tidak punya dropdown Stok; menu kasir hanya **Barang Masuk** agar tidak
  menampilkan tautan yang berujung 403.
- Filter tanggal riwayat memakai input `type="date"`; tanggal yang tidak valid
  diabaikan (bukan error), sama seperti filter lain.
- Harga beli baru di barang masuk opsional: kosong berarti harga lama tetap.

## Tahap 5 — Layar kasir dan transaksi

**Status:** selesai · tag `tahap-5`

**Yang dibangun**

- Migrasi `0004_transaksi.sql` (disalin dari bagian 7).
- Model `MetodeBayar`, `StatusTransaksi`, `Transaksi`, `TransaksiItem`, dan
  `format_nomor` (`src/models/transaksi.rs`); `ItemKeranjang`, `BarisKeranjang`,
  `Keranjang` (`src/models/keranjang.rs`); konstanta `MAKS_NOMINAL`.
- `src/services/keranjang.rs`: `isi` (subtotal dengan `checked_*`), `tambah`
  (`INSERT ... ON CONFLICT DO UPDATE`), `ubah_jumlah` (0 menghapus), `kosongkan`.
- `src/services/transaksi.rs`: `hitung_pembayaran` (fungsi murni), `bayar`
  (8 langkah bagian 8.3 dalam satu transaksi database), `ambil` (kasir hanya
  transaksinya sendiri, selain itu 404), `item`.
- `services::produk::cari_untuk_kasir` (aktif, maks. 20) dan `cari_barcode_aktif`;
  `services::pengaturan::simpan`.
- Rute `/kasir`, `/kasir/cari`, `/kasir/scan`, `/kasir/keranjang`,
  `/kasir/keranjang/{produk_id}`, `/kasir/kosongkan`, `/kasir/ringkasan`,
  `/kasir/bayar`, `/transaksi/{id}/struk`, `/pengaturan`.
- Template `kasir/layar.html`, `_hasil_cari.html`, `_keranjang.html`,
  `_ringkasan.html`, `_pesan.html`, `transaksi/struk.html`, `pengaturan/form.html`;
  `static/struk.css`; menu **Pengaturan** untuk pemilik.

**Cara mencoba**

1. Buka **Kasir**. Ketik "air": hasil muncul tanpa menekan Enter. Klik **+**.
2. Ketik `8990000000011` lalu Enter (seperti scanner): mi instan langsung masuk
   keranjang dan kotak cari kosong lagi.
3. Tekan **+** di keranjang, klik **Uang pas** atau **20.000**: ringkasan dan
   kembalian dihitung ulang. Pilih QRIS: field uang dibayar tersembunyi.
4. Tekan **F9**: halaman pindah ke struk `TRX-YYYYMMDD-NNNNNN`. **Cetak** membuka
   dialog cetak; **Transaksi baru** kembali ke layar kasir dengan keranjang kosong.
5. **Pengaturan**: ubah nama toko dan lebar struk 80 mm, lalu buka struk lagi.

**Tes:** `tests/transaksi.rs` (keranjang menjumlahkan, stok melebihi ditolak,
jumlah 0 menghapus, mengurangi selalu boleh, produk nonaktif, keranjang per kasir,
harga terkini; checkout berhasil dengan stok, mutasi, keranjang, nomor WIB, dan
salinan harga; harga dikunci; stok kurang membuat rollback penuh; diskon melebihi
subtotal; tunai kurang; non-tunai kembalian 0; produk nonaktif; keranjang kosong;
dua kasir berebut stok terakhir; klik ganda Bayar), `tests/kasir.rs` (layar,
pencarian aktif maks. 20 dan tombol nonaktif untuk stok 0, scan cocok dan tidak
cocok, pesan kasir status 200 dengan `HX-Retarget`, ringkasan, bayar → `HX-Redirect`,
struk kasir lain 404 dan tanda DIBATALKAN, pengaturan), serta unit test
`hitung_pembayaran`, `format_nomor`, dan enum.

**Verifikasi manual:** alur lengkap dicoba di Chrome (cari, tambah, scan dengan
Enter, ubah jumlah, uang pas, QRIS, nominal 20.000, F9, struk, bayar dengan keranjang
kosong) tanpa error di konsol. Tombol **Cetak** tidak diklik saat verifikasi otomatis
karena dialog cetak browser memblokir otomasi; tombolnya memakai `data-aksi="cetak"`
yang sama dengan yang ditangani `app.js`.

**Keputusan di luar dokumen**

- `bayar` mengunci baris keranjang **dan** produk (`FOR UPDATE` tanpa `OF`). Jika
  hanya produk yang dikunci, request Bayar kedua dari klik ganda masih membaca
  keranjang lama dan bisa membuat transaksi kedua. Dengan baris keranjang ikut
  dikunci, request kedua menunggu lalu mendapati keranjang kosong.
- Mengurangi jumlah di keranjang selalu boleh walaupun stok sudah turun di bawah
  jumlah keranjang; hanya menambah yang diperiksa terhadap stok dan status aktif.
- Pesan stok di keranjang: "Stok tersisa N (nama produk)".
- Mutasi `penjualan` diberi catatan berisi nomor transaksi.
- Urutan panel kanan: keranjang → `#form-bayar` (diskon, metode, dibayar, nominal)
  → `#ringkasan` → tombol Bayar. Ringkasan hanya berisi angka dan catatan singkat,
  jadi `#form-bayar` tidak pernah ditukar.
- Panel ringkasan tidak pernah error: isian yang belum lengkap atau salah tampil
  sebagai catatan kecil (misalnya "Uang dibayar kurang Rp5.500").
- Kotak cari kasir memakai `hx-sync="closest form:drop"`, agar pencarian tertunda
  (delay 300 ms) tidak menimpa hasil scan barcode.
- `app.js` mencegah `#form-bayar` terkirim sebagai form biasa saat Enter ditekan.
- Diskon dan uang dibayar dibatasi `MAKS_NOMINAL` (Rp1 triliun).
- Struk menampilkan baris metode dan jumlah dibayar; baris kembalian hanya untuk tunai.
- Jumlah di keranjang diubah dengan tombol −, +, dan × sesuai dokumen (belum bisa
  diketik langsung; dijadikan latihan di B5).
- Batas panjang pengaturan: nama toko 100, alamat 200, telepon 30, catatan 200 karakter.
- Di template, nilai `Option<i64>` hasil `if let` ditulis `(*k)|rupiah`, karena
  filter menerima `Borrow<i64>` dan `if let` mengikat referensi.

## Tahap 6 — Riwayat, pembatalan, dan laporan

**Status:** selesai · tag `tahap-6`

**Yang dibangun**

- `src/models/laporan.rs`: `Periode` (validasi maks. 366 hari, `batas_utc`,
  `semua_tanggal`), `RingkasanPenjualan`, `PenjualanHarian`, `ProdukTerlaris`,
  `PenjualanKategori`, `RincianKategori`, `PenjualanMetode`.
- `src/services/laporan.rs`: `hitung_ringkasan` dan `laba_kotor` (fungsi murni),
  `ringkasan`, `per_hari` (SQL `AT TIME ZONE` + `BTreeMap` untuk mengisi hari
  kosong), `produk_terlaris`, `per_kategori` (dengan baris diskon), `per_metode`,
  `csv_penjualan`.
- `services::transaksi::daftar` (filter tanggal, kasir, status; kasir dipaksa
  melihat miliknya sendiri) dan `batalkan` (bagian 8.4).
- Rute `/transaksi`, `/transaksi/{id}`, `/transaksi/{id}/batal`, `/dasbor` (lengkap),
  `/laporan/penjualan`, `/laporan/penjualan.csv`.
- Template `transaksi/daftar.html`, `transaksi/detail.html`, `dasbor/index.html`,
  `laporan/penjualan.html`; menu **Transaksi** (semua) dan **Laporan** (pemilik).
- Dependency `csv` ditambahkan (tercantum di bagian 4, ditunda sampai dipakai).

**Cara mencoba**

1. Buat beberapa transaksi di layar kasir.
2. **Dasbor**: empat kartu angka hari ini, batang omzet 7 hari, produk terlaris,
   dan stok menipis.
3. **Transaksi**: saring per tanggal, kasir, dan status; buka detailnya. Pemilik
   melihat laba kotor dan form **Batalkan transaksi** (isi alasan, konfirmasi).
   Setelah batal, detail dan struk menampilkan DIBATALKAN dan stok kembali.
4. **Laporan**: bawaan bulan berjalan; ubah rentang lalu **Ekspor CSV**.
5. Login sebagai kasir: riwayat hanya berisi transaksinya sendiri, dan membuka
   `/transaksi/<id milik kasir lain>` menghasilkan 404.

**Tes:** `tests/laporan.rs` dengan data terkendali (4 transaksi di 2 hari, satu
pukul 00.30 WIB, satu dibatalkan): omzet 49.000, 3 transaksi, rata-rata 16.333,
laba kotor 9.000, pengelompokan per hari WIB, produk terlaris, per kategori
(Σ − diskon = omzet), per metode, laporan kosong, halaman laporan, CSV (BOM, `;`,
nama file, baris 00.30), dasbor, akses. `tests/riwayat.rs`: pembatalan
mengembalikan stok dan tidak bisa diulang, dua pembatalan bersamaan, aturan
pembatalan (kasir, alasan kosong, tidak ada), batal lewat htmx dan form biasa,
kasir hanya melihat transaksinya sendiri, filter riwayat. Unit test `Periode`,
`hitung_ringkasan`, `laba_kotor`, `buat_batang`, `baca_periode`.

**Verifikasi manual:** dasbor, laporan, detail transaksi, dan CSV dicek di Chrome
dan dengan `curl` atas data dari uji Tahap 5; angkanya cocok dengan hitungan
manual (omzet Rp11.000, laba kotor 11.000 − (2 × 2.900 + 2.800) = Rp2.400).
Tombol **Batalkan** tidak diklik di browser karena dialog `hx-confirm` memblokir
otomasi; alurnya dicakup tes HTTP. **Belum diverifikasi:** membuka file CSV di
Microsoft Excel berbahasa Indonesia (formatnya sudah sesuai: BOM UTF-8, pemisah
`;`, angka tanpa pemisah ribuan, tanggal `dd/mm/yyyy HH:MM`).

**Keputusan di luar dokumen**

- CSV hanya berisi transaksi `selesai`, sesuai aturan "semua angka penjualan hanya
  menghitung transaksi selesai". Tanggal di CSV memakai format tampilan aplikasi.
- Produk terlaris dikelompokkan per `produk_id` dengan nama produk saat ini.
- Rincian kategori dikelompokkan per `kategori.id`; produk tanpa kategori tampil
  sebagai "Tanpa kategori".
- Rentang laporan yang tidak sah menampilkan pesan dan kembali ke bulan berjalan
  (halaman), atau 422 (CSV).
- `batalkan` juga memeriksa peran di service (`Terlarang` untuk kasir), selain
  extractor `Pemilik` di rute. Alasan maks. 200 karakter dan menjadi catatan mutasi
  `pembatalan`.
- Laba kotor di detail transaksi hanya tampil untuk pemilik (kasir tidak melihat
  harga modal, sama seperti Tahap 3).
- Dasbor menampilkan maksimal 10 produk menipis, dengan tautan ke daftar lengkap.
- Label hari di grafik memakai nama hari Indonesia singkat (Sen, Sel, ...).
- Lebar batang dikirim lewat atribut `style`, sesuai dokumen; CSP Tahap 7 sudah
  mengizinkan `style-src 'unsafe-inline'`.

## Tahap 7 — Pengerasan kualitas dan keamanan

**Status:** selesai · tag `tahap-7`

**Yang dibangun**

- Header keamanan di semua respons, termasuk halaman error dan file statis
  (`SetResponseHeaderLayer::overriding`): CSP persis seperti dokumen,
  `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin`.
- `src/services/batas_login.rs`: maksimal 5 percobaan login tanpa berhasil per
  username dalam 15 menit, disimpan di memori (`Arc<BatasLogin>` di `AppState`,
  data di dalam `Mutex`). Ditolak dengan status 429 dan pesan "Terlalu banyak
  percobaan, coba lagi nanti". Tugas latar setiap jam juga membuang catatan lama.
- Batas body request 64 KB (`RequestBodyLimitLayer`) dan timeout 30 detik
  (`TimeoutLayer`).
- Penampil error kini juga menangani error yang tidak lewat `AppError`:
  penolakan extractor axum (400/422/415), metode salah (405), file statis tidak
  ada (404), body terlalu besar (413), dan timeout. Semuanya menjadi halaman ramah
  berbahasa Indonesia, atau teks polos untuk htmx (ditampilkan `app.js`).
- Halaman error 403/404/500 dan penanganan `htmx:responseError` di `app.js` sudah
  ada sejak Tahap 1–2; di tahap ini diperluas seperti di atas.
- Tinjauan kode: tidak ada `unwrap()`/`expect()` di kode aplikasi (di luar startup
  dan tes); `Config` dan struct form berisi password tidak men-derive `Debug`
  (`PenggunaForm` diperbaiki); log hanya memuat username, bukan password, token,
  atau hash; template tanpa JavaScript inline dan tanpa `|safe`.

**Cara mencoba**

```bash
curl -I http://localhost:3000/login     # tiga header keamanan terlihat
```

- Login dengan password salah 5 kali: percobaan ke-6 ditolak, walaupun
  password-nya benar. Username lain tetap bisa login.
- Buka `/transaksi/abc` atau `/static/tidak-ada.css`: halaman error ramah.

**Tes:** `tests/akses.rs` berisi matriks hak akses berbasis tabel: setiap rute di
bagian 9 (47 baris) diuji sebagai tamu, kasir, dan pemilik. Tamu diarahkan ke
`/login`, kasir mendapat 403 di rute pemilik, dan peran yang berhak tidak pernah
mendapat 404/405/500. Ada juga tes tamu htmx yang mendapat `HX-Redirect`.
`tests/keamanan.rs`: CSP sesuai dokumen, header di semua jenis respons (HEAD,
halaman, statis, redirect, 403, 404, health), blokir setelah 5 percobaan, reset
setelah berhasil, body > 64 KB dengan dan tanpa `Content-Length`, penolakan di luar
handler, halaman error. Unit test `BatasLogin`, termasuk 20 thread bersamaan yang
hanya 5 di antaranya diizinkan. Total 142 tes lulus.

**Verifikasi manual:** `curl -I` menampilkan ketiga header. Di Chrome, 20 halaman
(semua halaman bagian 9 ditambah halaman error 404 dan 400) dan alur htmx kasir
(cari, tambah ke keranjang) dicek tanpa satu pun pelanggaran CSP. Pelanggaran
dibaca lewat `ReportingObserver` dengan `buffered: true`, karena alat pembaca
console tidak menangkap pesan CSP dari browser. Cara deteksi ini sudah dibuktikan
dengan menyisipkan skrip inline secara sengaja: skrip itu diblokir dan
pelanggarannya terbaca. Timeout 30 detik tidak dites otomatis karena tes harus
menunggu 30 detik; konfigurasinya dicek lewat kode dan saat kompilasi.

**Keputusan di luar dokumen**

- Timeout memakai status 503, bukan 408 bawaan lama `tower-http`. Chrome mengirim
  ulang request, termasuk POST, yang dibalas 408 di koneksi keep-alive, padahal di
  sini handler-nya yang lambat.
- Percobaan login dicatat *sebelum* password diperiksa, lalu dihapus jika login
  berhasil. Pemeriksaan dan pencatatan berada dalam satu kunci `Mutex`, sehingga
  request yang datang bersamaan tidak bisa melewati batas 5.
- Username dinormalkan (`trim` + huruf kecil) sebelum dihitung. Percobaan yang
  ditolak karena blokir tidak ikut dicatat, jadi blokir berakhir 15 menit setelah
  percobaan tercatat yang paling lama (jendela bergeser).
- Pembatas memakai username saja, sesuai dokumen. Konsekuensinya, orang lain bisa
  sengaja mengunci akun seseorang selama 15 menit. Ini diterima untuk toko kecil;
  pembatas per IP ditunda (bagian 14).
- Halaman error memakai layout tamu (tanpa menu), juga untuk pengguna yang sudah
  login, agar halaman error tidak perlu membaca sesi.
- Batas 64 KB berlaku untuk semua request. Batas bawaan axum (2 MB) tetap ada,
  tetapi yang lebih kecil yang berlaku.
- Tes matriks membuat sesi langsung lewat `services::auth::buat_sesi` (tanpa
  argon2) dan memakai sesi baru di setiap request, sehingga `/logout` dan aksi
  lain tidak saling memengaruhi.

## Tahap 8 — Rilis dan deploy

**Status:** selesai; CI lulus di GitHub sejak push 2026-12-04 (lihat di bawah)
· tag `tahap-8`

**Yang dibangun**

- `Dockerfile` multi-stage: `rust:1.100-bookworm` → `debian:bookworm-slim`,
  pengguna non-root (uid 10001), cache mount BuildKit, `cargo build --release
  --locked`. Hanya binary dan `static/` yang disalin. Image akhir 140 MB, binary
  9,3 MB. `.dockerignore` mengecualikan `target`, `.git`, `.env`, `docs`, `tests`.
- `[profile.release]`: `lto = "thin"`, `codegen-units = 1`, `strip = true`.
- `docker-compose.prod.yml`: `app` (menunggu `db` sehat), `db` (volume persisten,
  tanpa port publik), `caddy` (80/443). Semua `restart: unless-stopped` dan log
  driver `local` (berotasi).
- `Caddyfile`: `{$DOMAIN:localhost}` → `reverse_proxy app:3000`, dengan kompresi.
- `.env.prod.example`: contoh konfigurasi produksi.
- `.github/workflows/ci.yml`: fmt, clippy, dan test di setiap push dan pull
  request, dengan service container PostgreSQL 17 dan `Swatinem/rust-cache`.
- `scripts/backup.sh`: `pg_dump --clean --if-exists` + gzip bertanggal, file
  sementara dan `trap` agar tidak ada backup setengah jadi, retensi 14 hari,
  contoh cron dan perintah restore di kepala skrip.
- `docs/DEPLOY.md`: VPS Ubuntu, Docker, DNS A record, `.env` produksi,
  menjalankan, backup, uji restore, pembaruan, log, dan tabel masalah umum.
- `README.md`: daftar fitur, menjalankan lokal, deploy, panduan.
- `src/main.rs`: warna log ANSI hanya jika stdout adalah terminal.

**Verifikasi**

- `docker compose -f docker-compose.prod.yml up --build` berjalan di lokal dengan
  Caddy melayani `localhost`: HTTP dialihkan ke HTTPS (308), HTTPS membawa ketiga
  header keamanan, aplikasi berjalan sebagai uid 10001. Login lewat HTTPS
  berhasil dengan cookie `Secure` dan `HttpOnly`, cek Origin menolak origin asing
  (403) dan menerima `https://localhost`.
- Restore terbukti: data diisi (seed demo dan satu transaksi lewat HTTP), lalu
  `scripts/backup.sh` dijalankan, volume database dihapus total, dan backup
  di-restore ke PostgreSQL kosong dengan perintah di `DEPLOY.md`. Jumlah baris
  semua tabel dan checksum isi `produk` dan `transaksi` identik. Aplikasi jalan
  lagi, termasuk sesi login lama. Restore ke database yang sudah berisi dan sudah
  diubah juga diuji (PostgreSQL sementara): hasilnya identik dengan kondisi saat
  backup.
- Retensi backup: file berumur 20 hari terhapus, yang berumur 5 hari tetap ada.
- `docker compose stop app` memicu graceful shutdown (log "server berhenti dengan
  rapi").
- **CI di GitHub sudah lulus** (diverifikasi 2026-12-04 setelah push ke `main`):
  run 47328966705, job `latihan-rust` (25 detik) dan job fmt, clippy, dan tes
  (2 menit 52 detik) keduanya hijau. Saat Tahap 8 selesai, workflow belum pernah berjalan karena
  commit belum di-push; `docker-compose.prod.yml` sudah lolos
  `docker compose config`.
- Belum diverifikasi: deploy ke VPS dan domain sungguhan (sertifikat Let's
  Encrypt). Yang sudah dites hanya Caddy dengan CA lokal untuk `localhost`.

**Keputusan di luar dokumen**

- Versi Rust di Dockerfile dikunci (`1.100`, sama dengan yang dipakai saat
  pengembangan) agar build ulang di server bisa diulang persis. CI memakai stable
  terbaru, sehingga lint baru terlihat lebih dulu di CI.
- Compose produksi diberi `name: kasir-umkm-prod`. Tanpa nama ini, proyeknya
  bernama sama dengan compose pengembangan (nama folder), sehingga service `db`
  dan volume `data_db` bertabrakan dengan database pengembangan.
- `DATABASE_URL` di compose dirangkai dari `POSTGRES_PASSWORD`, jadi password
  database ditulis sekali, dan harus huruf dan angka saja (dirangkai ke URL).
- `env_file: ${ENV_FILE:-.env}`: di server cukup `.env`; untuk mencoba di laptop
  bisa memakai file lain tanpa mengganggu `.env` pengembangan.
- Backup berupa SQL polos + gzip (bukan format custom `pg_restore`), agar mudah
  diperiksa dan di-restore hanya dengan `psql`.
- Image runtime tanpa `curl` dan tanpa `HEALTHCHECK` untuk app; yang wajib hanya
  `app` menunggu `db` sehat.
- Tanpa HSTS di Caddyfile: HSTS untuk `localhost` akan "menempel" di browser saat
  mencoba di laptop. Bisa ditambahkan di server.
- `.gitignore` kini mengecualikan semua `.env.*` kecuali file contoh.

## Tahap 9 — Panduan belajar

**Status:** selesai; kedua job CI lulus di GitHub (run 47328966705) · tag
`tahap-9`. Panduan diperbaiki lagi sesudahnya, lihat "Perbaikan panduan" di
bawah.

**Yang dibangun**

- `latihan-rust/`: proyek Cargo terpisah dengan `[workspace]` kosong. Dependency
  hanya `thiserror` 2.0.21 dan `tokio` 1.54.1 (fitur `full`). Fitur `solusi`
  menyalakan `src/solusi/`. `Cargo.lock` ikut di-commit agar CI memakai versi
  yang sama.
  - `src/latihan/a01.rs`–`a12.rs`: 36 tes, 2–3 latihan per bab, fungsi berisi
    `todo!()`. Modul tes memakai `#[cfg(not(feature = "solusi"))] use super::*;`
    dan `#[cfg(feature = "solusi")] use crate::solusi::aNN::*;`, sehingga tes
    yang sama menguji latihan atau jawaban.
  - `src/solusi/a01.rs`–`a12.rs`: jawaban.
  - `examples/a01_halo.rs`–`a12_tes.rs`: sumber semua cuplikan di bab A.
- `docs/panduan/A01-persiapan.md`–`A12-tes.md`, dengan format bagian 13:
  tujuan, konsep dengan contoh dari `latihan-rust/examples/`, "Di proyek kasir"
  dengan rujukan file, latihan, dan ringkasan.
- `docs/panduan/README.md` (daftar isi, prasyarat, urutan, dua cara mengikuti,
  tag Git, database saat berpindah ke tag lama, proyek latihan, cara membaca
  cuplikan), `C01-langkah-lanjut.md` (rangkuman, cara mengerjakan fitur baru,
  ide dari bagian 14 dengan titik awal, sumber belajar resmi), dan
  `glosarium.md` (sekitar 110 istilah dengan tautan ke bab).
- Tinjauan B1–B8 dengan skrip yang membandingkan setiap baris cuplikan
  berkomentar path dengan `git show tahap-N:path` (spasi dan koma penutup
  diabaikan, baris berisi `...` dilewati). Perbaikan:
  - B1: komentar `unsigned_abs()` disamakan dengan kode.
  - B4: query riwayat mutasi kini menyertakan `LIMIT $5 OFFSET $6`.
  - B5: `hitung_pembayaran` disalin ulang dari kode (cek diskon negatif dan
    komentar non-tunai sebelumnya terlewat). Kerangka `bayar` ditandai
    "garis besar". Pesan `assert_eq!` di tes balapan disamakan. Tiga cuplikan
    HTML layar kasir diganti potongan persis dari `templates/kasir/layar.html`
    dan `_keranjang.html` (sebelumnya disederhanakan tanpa atribut aksesibilitas).
  - B6: komentar yang tidak ada di kode dipindah dari cuplikan `.bind` ke teks.
  - B8: langkah CI ditulis dengan `name:` seperti di `ci.yml`.
  - Semua bab B sudah menyebut tag-nya dan menautkan bab A yang relevan.
- `.github/workflows/ci.yml`: job baru `latihan` (`working-directory:
  latihan-rust`): `cargo build --examples` dan `cargo test --features solusi`,
  dengan `rust-cache` `workspaces: latihan-rust`.
- `README.md`: bagian panduan menautkan `docs/panduan/README.md`,
  `latihan-rust/`, dan glosarium.

**Cara mencoba**

```bash
cd latihan-rust
cargo test a01                     # gagal: not yet implemented
cargo test --features solusi       # 36 lulus
cargo run --example a04_ownership
cargo test --example a12_tes       # 4 lulus (tes di dalam contoh)
```

Lalu buka `docs/panduan/README.md` dan mulai dari A1.

**Verifikasi**

- Proyek utama: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D
  warnings`, dan `cargo test` lulus (142 tes).
- `latihan-rust/`: `cargo fmt --all -- --check` bersih; `cargo build --examples`
  tanpa peringatan; `cargo test --features solusi` 36 lulus; `cargo test` tanpa
  fitur 35 gagal, semuanya `not yet implemented`, dan 1 lulus
  (`pesan_error_dari_thiserror` di a06 menguji tipe error yang sudah
  disediakan). `cargo test a04` hanya menjalankan tes bab A4. `cargo clippy
  --all-targets -- -D warnings` bersih dengan dan tanpa fitur `solusi`.
- Semua contoh dijalankan dan keluarannya sesuai komentar di bab.
- Skrip cuplikan: 120 blok berkomentar path di bab A dan B cocok dengan sumbernya
  (bab A terhadap `latihan-rust/`, bab B terhadap tag masing-masing). Cuplikan
  tanpa path di bab B yang tidak ditemukan di tag hanya ada di bagian "Latihan
  pengembangan" (petunjuk jawaban).
- Pemeriksa tautan: 231 tautan relatif di `README.md`, `CLAUDE.md`, dan `docs/`
  (termasuk anchor) menunjuk ke file yang ada. Semua file di tabel bagian 13 ada.
- `ci.yml` di-parse dengan crate `yaml-rust2` (program sementara di `target/`,
  tidak di-commit): dua job, `periksa` dan `latihan`, dengan langkah sesuai
  harapan.
- **CI di GitHub sudah lulus** (diverifikasi 2026-12-04 setelah push ke `main`):
  run 47328966705, job `latihan-rust` (25 detik) dan job fmt, clippy, dan tes
  (2 menit 52 detik) keduanya hijau.
- Belum diverifikasi: langkah pemasangan Rust di A1 pada Windows, Linux, dan
  macOS yang masih bersih. Semua perintah `cargo` selama pengerjaan dijalankan
  di container Linux (lihat catatan lingkungan di atas).

**Keputusan di luar dokumen**

- `src/latihan/mod.rs` mematikan `unused_variables`, `unused_imports`, dan
  `clippy::ptr_arg`, karena fungsi yang masih `todo!()` belum memakai
  parameternya. Komentar modul mengajak pembaca menghapus ketiganya setelah
  latihan selesai.
- Beberapa contoh sengaja memakai pola yang ditegur clippy demi pengajaran
  (`&String` di A4, perulangan `for` manual di A5 sebelum iterator diajarkan,
  `push` berurutan dan `vec!` di A7). Pola itu dipertahankan dengan
  `#[allow(clippy::...)]` dan komentar yang menyebut saran clippy-nya.
- Cuplikan yang menunjukkan kerangka, bukan kode persis, diberi label
  "garis besar" atau "diringkas" di komentar path-nya; `docs/panduan/README.md`
  menjelaskan konvensi ini.
- Job CI `latihan` tidak menjalankan clippy (bagian 12 hanya meminta build
  contoh dan tes solusi), walaupun saat ini clippy bersih.
- Skrip pemeriksa cuplikan dan tautan tidak di-commit; keduanya alat bantu
  sekali pakai saat tinjauan.

## Perbaikan panduan (setelah Tahap 9)

**Status:** selesai · commit `panduan: ...` di `main`; tag tidak diubah, jadi
`tahap-9` tetap berisi panduan versi pertama.

Pemilik proyek meminta panduan yang bisa diikuti langkah demi langkah oleh orang
yang baru pertama belajar Rust, dari folder kosong sampai aplikasi selesai.

**Yang diubah**

- **B1–B8 ditulis ulang** menjadi "Langkah 1, 2, ..." dari folder kosong sampai
  `tahap-8`. Setiap langkah berisi instruksi "Buat", "Ganti isi" (diff, lalu isi
  lengkap di blok `<details>`), atau "salin dari tag" untuk file vendor, disusul
  "Periksa" dengan perintah dan hasil yang diharapkan (termasuk jumlah tes).
  B1 diawali bagian "Sebelum mulai" yang berlaku untuk semua bab B: alat, Git
  Bash di Windows, dua folder (repo panduan dan folder proyek), variabel `REPO`,
  dan cara membaca langkah. B2 menjelaskan cara mulai dari tag mana pun.
- **A13 — Dasar web dan database** (baru): HTTP, metode, kode status, header,
  form, cookie dan sesi, HTML dari server, htmx, SQL (`SELECT`, `JOIN`,
  `GROUP BY`, `LIMIT`/`OFFSET`, parameter `$1`), transaksi database dan
  `FOR UPDATE`, migrasi.
- **A4** ditambah stack dan heap (dengan diagram), cara membaca pesan error
  ownership (`E0382`, `E0502`) beserta perbaikannya. **A8** ditambah trait bound,
  pesan error `E0369`, dan `where` (termasuk membaca tanda tangan
  `tokio::spawn`). **A11** ditambah `async move` (`E0373`), `'static` sebagai
  syarat, dan `Send`/`Sync` (pesan "future cannot be sent between threads
  safely"). Semua pesan error dikutip dari rustc 1.100.1 sungguhan.
- **Rujukan maju diperbaiki:** A4 menjelaskan `Some`/`None` singkat sebelum
  `Option` dibahas di A5; A5 menjelaskan closure saat pertama dipakai; A6
  menjelaskan `|_|` dan turbofish; A7 ditambah `|_|`, `||`, blok, dan `move`;
  A10 menjelaskan `'static` sebagai syarat tipe.
- **Cuplikan bab A** yang mencampur definisi fungsi dengan baris dari isi `main`
  kini dibungkus `fn main() { // ... }` (26 cuplikan di A2, A3, A5–A8, A10,
  A11).
- **Cek pemahaman** 4–7 soal dengan jawaban di `<details>` di akhir A1–A13.
  Kode di soal dan jawaban dicoba dengan compiler.
- `latihan-rust/examples/a08_trait.rs` (fungsi `tampilkan_generic`, `label`,
  `cetak_semua`) dan `a11_async.rs` (kunci dilepas sebelum `.await`) ditambah
  contoh yang dikutip di bab.
- `docs/panduan/README.md` (A13, Cara 2 yang baru, Git Bash, cara membaca diff),
  glosarium (15 istilah baru, rujukan A13), C01, dan `README.md`.

**Verifikasi**

- **Replay otomatis**: alat sementara mengekspor tag sebelumnya, menjalankan
  setiap instruksi bab B secara harfiah (menulis file, menyalin dari tag,
  menghapus), lalu menjalankan setiap "Periksa" di container. Setiap
  pemeriksaan harus berhasil tanpa satu pun baris `warning`, dan hasil akhir
  setiap bab harus identik byte demi byte dengan tag-nya (kecuali `docs/`,
  `latihan-rust/`, `CLAUDE.md`, dan `README.md`). Replay dijalankan per bab, lalu
  sekali lagi dari folder kosong melewati B1 sampai B8 berturut-turut.
- `latihan-rust/`: fmt, clippy `-D warnings`, `cargo build --examples`, dan
  `cargo test --features solusi` lulus; contoh A8 dan A11 dijalankan.
- Skrip cuplikan dan pemeriksa tautan lulus (lihat angka di bawah).
- Belum diverifikasi: `docker build` dan stack produksi pada langkah B8 tidak
  ikut di-replay (hanya `cargo build --release`); isinya sama dengan Tahap 8 yang
  sudah dites.

**Keputusan di luar dokumen**

- **`Cargo.toml` tumbuh bertahap.** Cargo 1.100 memberi peringatan
  ``unused dependency `X` `` untuk dependency langsung yang belum dipakai kode.
  Supaya setiap titik periksa bebas peringatan, B1 dan B2 memakai beberapa versi
  antara `Cargo.toml` yang ditulis tangan, dan dependency baru ditambahkan tepat
  saat pertama dipakai. Setiap kali `Cargo.toml` berubah, pembaca menyalin
  `Cargo.lock` dari tag (`git -C "$REPO" show tahap-N:Cargo.lock > Cargo.lock`),
  sehingga versi crate sama persis dengan yang sudah diuji; cargo membuang entri
  yang belum dipakai.
- **Penanda di komentar HTML.** Bab B memuat komentar HTML (tidak terlihat di
  GitHub) seperti `<!-- berkas: src/x.rs dari tahap-3 -->`,
  `<!-- beda: ... -->`, dan `<!-- uji: cargo test -->`. Penanda ini dipakai alat
  pengisi dan replay; isi blok kode di antaranya dihasilkan dari tag, bukan
  diketik ulang.
- Alat pengisi, replay, dan pemeriksa tidak di-commit, sama seperti skrip
  tinjauan Tahap 9.
- Windows: panduan meminta Git Bash, karena `>` di PowerShell 5.1 menulis
  UTF-16 sehingga file hasil `git show ... > file` rusak.

