# Glosarium

Istilah teknis yang dipakai di panduan, diurutkan menurut abjad. Bab di dalam
kurung adalah tempat istilah itu dijelaskan lebih lengkap.

## A

**argon2**: algoritma hash password yang sengaja lambat dan butuh banyak memori,
agar password sulit ditebak walaupun hash-nya bocor. ([B2](B02-login.md))

**Arc** (*Atomically Reference Counted*): pembungkus yang membuat satu data
dimiliki bersama oleh banyak bagian program atau thread. Data dibuang saat
pemilik terakhirnya selesai. ([A11](A11-async-dan-konkurensi.md))

**Askama**: crate template HTML yang memeriksa template saat kompilasi. Salah
nama variabel di template menjadi error compiler. ([B1](B01-fondasi.md))

**`async` / `await`**: cara menulis kode yang menunggu (database, jaringan) tanpa
menahan thread. `async fn` menghasilkan *future*, dan `.await` menjalankannya.
([A11](A11-async-dan-konkurensi.md))

**axum**: crate framework web untuk Rust yang dipakai proyek ini, dibangun di
atas tokio dan tower. ([B1](B01-fondasi.md))

## B

**`BIGINT`**: tipe bilangan bulat 64-bit di PostgreSQL, pasangan `i64` di Rust.
Dipakai untuk uang.

**bind parameter**: penanda `$1`, `$2` di SQL yang diisi nilai secara terpisah
dari teks query, sehingga input pengguna tidak bisa mengubah perintah SQL.
([A13](A13-dasar-web.md), [B3](B03-produk.md))

**BOM** (*byte order mark*): tiga byte di awal file teks yang memberi tahu Excel
bahwa file itu UTF-8. ([B6](B06-laporan.md))

**borrow checker**: bagian compiler yang memeriksa aturan peminjaman (*borrowing*).
([A4](A04-ownership.md))

**borrowing** (meminjam): memakai nilai lewat referensi `&` atau `&mut` tanpa
mengambil kepemilikannya. ([A4](A04-ownership.md))

## C

**Caddy**: web server yang dipakai sebagai *reverse proxy* di produksi, sekaligus
mengurus sertifikat HTTPS otomatis. ([B8](B08-rilis.md))

**cargo**: alat resmi Rust untuk membuat proyek, mengunduh dependency,
mengompilasi, dan menjalankan tes. ([A1](A01-persiapan.md))

**`Cargo.lock`**: file yang mencatat versi pasti setiap dependency, agar semua
orang memakai versi yang sama. ([A9](A09-modul-dan-crate.md))

**`checked_add`, `checked_sub`, `checked_mul`**: operasi angka yang mengembalikan
`None` saat overflow alih-alih panic atau berputar diam-diam.
([A2](A02-variabel-dan-tipe.md))

**CI** (*continuous integration*): pemeriksaan otomatis (format, lint, tes) yang
berjalan setiap kali kode dikirim ke repositori. Proyek ini memakai GitHub
Actions. ([B8](B08-rilis.md))

**clippy**: alat pemeriksa kode (*linter*) Rust dengan ratusan aturan tambahan.
Dijalankan dengan `cargo clippy`. ([A1](A01-persiapan.md))

**`clone`**: membuat salinan lengkap sebuah nilai. ([A4](A04-ownership.md))

**closure**: fungsi tanpa nama, ditulis `|x| x + 1`, yang bisa memakai variabel di
sekitarnya. ([A7](A07-koleksi-dan-iterator.md))

**commit**: satu titik simpan perubahan di Git.

**connection pool**: kumpulan koneksi database yang dibuka sekali lalu dipinjam
bergantian oleh setiap request. Di sqlx: `PgPool`. ([B1](B01-fondasi.md))

**cookie**: data kecil yang disimpan browser dan dikirim di setiap request. Proyek
ini menyimpan token sesi di cookie `HttpOnly`. ([A13](A13-dasar-web.md), [B2](B02-login.md))

**Copy**: trait untuk tipe kecil (angka, `bool`, `char`) yang disalin otomatis,
bukan dipindahkan. ([A4](A04-ownership.md))

**crate**: satu unit kompilasi Rust, berupa pustaka atau program. Crate buatan
orang lain diunduh dari crates.io. ([A9](A09-modul-dan-crate.md))

**CSP** (*Content Security Policy*): header yang memberi tahu browser sumber
script dan style mana yang boleh dijalankan. Membatasi dampak XSS.
([B7](B07-keamanan.md))

**CSRF** (*cross-site request forgery*): serangan yang membuat browser korban
mengirim form ke situs kita dari situs lain. Dicegah dengan cookie
`SameSite` dan pemeriksaan header `Origin`. ([B2](B02-login.md))

## D

**data race**: dua thread mengakses data yang sama bersamaan dan setidaknya satu
mengubahnya, sehingga hasilnya tidak menentu. Dicegah compiler Rust.
([A11](A11-async-dan-konkurensi.md))

**deadlock**: dua proses saling menunggu kunci yang dipegang yang lain, sehingga
keduanya berhenti selamanya. ([B5](B05-kasir.md))

**`derive`**: atribut yang meminta compiler menulis implementasi trait umum
secara otomatis, misalnya `#[derive(Debug, Clone)]`.
([A8](A08-trait-dan-generic.md))

**destructuring**: membongkar tuple, struct, atau enum menjadi variabel-variabel
terpisah, misalnya `let (nama, harga) = produk;`.
([A2](A02-variabel-dan-tipe.md))

**Docker**: alat untuk menjalankan program di dalam *container* yang terisolasi
dan mudah dipindahkan. ([B8](B08-rilis.md))

**docs.rs**: situs yang menampung dokumentasi semua crate di crates.io.
([A9](A09-modul-dan-crate.md))

**drop**: saat nilai dibuang dan memorinya dibebaskan, yaitu ketika pemiliknya
keluar dari scope. ([A4](A04-ownership.md))

## E

**edition**: versi bahasa Rust yang dipilih proyek di `Cargo.toml` (proyek ini
memakai `2024`). Edisi berbeda tetap bisa dipakai bersama.

**elision** (*lifetime elision*): aturan yang membuat compiler mengisi lifetime
sendiri dalam kasus umum. ([A10](A10-lifetime.md))

**enum**: tipe yang nilainya salah satu dari beberapa varian; setiap varian boleh
membawa data berbeda. ([A5](A05-struct-dan-enum.md))

**exhaustive** (lengkap): sifat `match` yang wajib menangani semua kemungkinan.
([A3](A03-fungsi-dan-alur.md))

**ekspresi** (*expression*): kode yang menghasilkan nilai. Lawannya *statement*.
([A3](A03-fungsi-dan-alur.md))

**extractor**: parameter handler axum yang mengambil data dari request, misalnya
`Form<T>`, `Path<T>`, atau `PenggunaLogin`. ([B2](B02-login.md))

## F

**feature** (fitur crate): bagian opsional sebuah crate yang dinyalakan di
`Cargo.toml`. ([A9](A09-modul-dan-crate.md))

**`FOR UPDATE`**: klausa SQL yang mengunci baris yang dibaca sampai transaksi
database selesai, agar tidak diubah proses lain di tengah jalan.
([A13](A13-dasar-web.md), [B5](B05-kasir.md))

**future**: nilai yang mewakili hasil pekerjaan async yang belum selesai.
([A11](A11-async-dan-konkurensi.md))

## G

**garbage collector**: mekanisme di banyak bahasa yang membebaskan memori secara
otomatis saat program berjalan. Rust tidak memakainya; ownership menggantikan
perannya. ([A4](A04-ownership.md))

**generic**: kode yang ditulis sekali untuk banyak tipe, misalnya `Vec<T>` atau
`fn terbesar<T>(...)`. ([A8](A08-trait-dan-generic.md))

**`GROUP BY`**: klausa SQL yang mengumpulkan baris bernilai sama menjadi satu
kelompok, biasanya bersama `SUM` atau `COUNT`, misalnya untuk laporan per produk.
([A13](A13-dasar-web.md))

## H

**handler**: fungsi yang menangani satu rute HTTP. ([B1](B01-fondasi.md))

**hash**: hasil fungsi satu arah dari sebuah data. Dari hash tidak bisa didapat
kembali data aslinya. ([B2](B02-login.md))

**header**: pasangan `Nama: nilai` di request atau respons HTTP, misalnya
`Content-Type`, `Location`, dan `Set-Cookie`. ([A13](A13-dasar-web.md))

**health check**: rute (`/health`) yang memberi tahu apakah aplikasi dan
databasenya sehat. ([B1](B01-fondasi.md))

**heap**: bagian memori untuk data yang ukurannya baru diketahui saat program
berjalan, seperti isi `String` dan `Vec`. Dibebaskan saat pemiliknya selesai.
([A4](A04-ownership.md))

**htmx**: pustaka JavaScript kecil yang membuat atribut HTML (`hx-get`,
`hx-post`) bisa memperbarui sebagian halaman dengan HTML dari server.
([A13](A13-dasar-web.md), [B3](B03-produk.md))

**`HttpOnly`**: atribut cookie yang membuatnya tidak bisa dibaca JavaScript.
([B2](B02-login.md))

## I

**immutable**: tidak bisa diubah. Variabel Rust immutable secara bawaan.
([A2](A02-variabel-dan-tipe.md))

**`impl`**: blok untuk menambahkan method ke tipe, atau mengimplementasikan trait
untuk tipe. ([A5](A05-struct-dan-enum.md))

**inlay hints**: keterangan tipe samar yang ditampilkan rust-analyzer di samping
kode. ([A1](A01-persiapan.md))

**iterator**: objek yang menghasilkan elemen satu per satu, dan bisa dirangkai
dengan `map`, `filter`, `sum`. ([A7](A07-koleksi-dan-iterator.md))

## J

**`JOIN`**: klausa SQL yang menggabungkan baris dari dua tabel menurut
kondisi, misalnya produk dengan kategorinya. `LEFT JOIN` tetap menyertakan baris
tabel kiri yang tidak punya pasangan. ([A13](A13-dasar-web.md))

## K

**kode status**: tiga digit di awal respons HTTP yang menyatakan hasilnya,
misalnya `200` (berhasil), `303` (pindah alamat), `404` (tidak ada), dan `500`
(kesalahan server). ([A13](A13-dasar-web.md))

## L

**lazy** (malas): sifat iterator yang tidak bekerja sampai hasilnya diminta.
([A7](A07-koleksi-dan-iterator.md))

**Let's Encrypt**: lembaga yang memberi sertifikat HTTPS gratis. Caddy memintanya
otomatis. ([B8](B08-rilis.md))

**lifetime**: rentang waktu sebuah referensi sah dipakai, ditulis `'a`.
([A10](A10-lifetime.md))

**lint**: aturan pemeriksaan kode yang menandai pola yang rawan salah atau kurang
rapi. ([A1](A01-persiapan.md))

## M

**makro** (*macro*): kode yang menghasilkan kode, ditandai tanda seru, misalnya
`println!` dan `vec!`. ([A1](A01-persiapan.md))

**`match`**: ekspresi yang memilih cabang berdasarkan pola nilai.
([A3](A03-fungsi-dan-alur.md))

**method**: fungsi milik sebuah tipe, dipanggil dengan titik:
`produk.nilai_stok()`. ([A5](A05-struct-dan-enum.md))

**middleware**: lapisan yang membungkus semua handler, misalnya untuk menambah
header atau mencatat log. ([B7](B07-keamanan.md))

**migrasi**: file SQL bernomor yang mengubah struktur database selangkah demi
selangkah. Migrasi yang sudah dijalankan tidak boleh diubah.
([A13](A13-dasar-web.md), [B1](B01-fondasi.md))

**modul**: wadah untuk mengelompokkan kode, dibuat dengan `mod`.
([A9](A09-modul-dan-crate.md))

**monomorphization**: proses compiler membuat salinan kode generic untuk setiap
tipe yang dipakai, sehingga generic tidak memperlambat program.
([A8](A08-trait-dan-generic.md))

**move**: perpindahan kepemilikan nilai dari satu variabel ke variabel lain.
Kata kunci `move` pada closure (`move || ...`) dan blok async (`async move`)
memindahkan variabel yang dipakai ke dalamnya. ([A4](A04-ownership.md),
[A11](A11-async-dan-konkurensi.md))

**`mut`**: kata kunci yang membuat variabel bisa diubah.
([A2](A02-variabel-dan-tipe.md))

**Mutex** (*mutual exclusion*): kunci yang memastikan hanya satu thread yang
mengubah data pada satu waktu. ([A11](A11-async-dan-konkurensi.md))

## O

**`Option`**: enum `Some(nilai)` atau `None`, pengganti null di Rust.
([A5](A05-struct-dan-enum.md))

**overflow**: hasil perhitungan melewati batas tipe angka.
([A2](A02-variabel-dan-tipe.md))

**ownership** (kepemilikan): aturan bahwa setiap nilai punya tepat satu pemilik,
dan dibuang saat pemiliknya selesai. ([A4](A04-ownership.md))

## P

**panic**: program (atau satu thread) berhenti karena keadaan yang seharusnya
tidak terjadi. ([A6](A06-error.md))

**partial**: template yang menghasilkan potongan HTML, bukan halaman lengkap,
untuk dikirim sebagai balasan request htmx. Namanya diawali garis bawah, misalnya
`_baris.html`. ([A13](A13-dasar-web.md), [B3](B03-produk.md))

**pointer** (penunjuk): nilai yang berisi alamat data lain di memori. `String`
menyimpan pointer ke isi teksnya di heap. ([A4](A04-ownership.md))

**pola** (*pattern*): bentuk yang dicocokkan di `match`, `if let`, dan `let`,
misalnya `Some(x)` atau `1..=5`. ([A3](A03-fungsi-dan-alur.md))

**Post/Redirect/Get**: pola membalas `POST` yang berhasil dengan status `303`
dan header `Location`, supaya *refresh* tidak mengirim form yang sama dua kali.
([A13](A13-dasar-web.md), [B3](B03-produk.md))

**PostgreSQL**: database relasional yang dipakai proyek ini (versi 17).

## Q

**query string**: bagian URL setelah `?`, berupa pasangan `nama=nilai` yang
dipisah `&`, misalnya `?q=teh&halaman=2`. Dibaca dengan extractor `Query`.
([A13](A13-dasar-web.md))

## R

**race condition** (kondisi balapan): hasil program bergantung pada urutan dua
proses yang berjalan bersamaan, misalnya dua kasir menjual stok terakhir.
([B5](B05-kasir.md))

**rate limiting** (pembatasan laju): membatasi berapa kali sebuah aksi boleh
dicoba dalam rentang waktu, misalnya login gagal. ([B7](B07-keamanan.md))

**referensi**: pinjaman atas nilai milik variabel lain, ditulis `&x` atau `&mut x`.
([A4](A04-ownership.md))

**request** dan **respons**: pesan HTTP dari browser ke server dan jawabannya.
Request berisi metode, path, header, dan body; respons berisi kode status,
header, dan body. ([A13](A13-dasar-web.md))

**`Result`**: enum `Ok(nilai)` atau `Err(error)` untuk fungsi yang bisa gagal.
([A6](A06-error.md))

**reverse proxy**: server di depan aplikasi yang menerima request dari internet
lalu meneruskannya ke aplikasi. ([B8](B08-rilis.md))

**runtime** (async): mesin yang menjalankan future dan mengatur giliran tugas.
Proyek ini memakai tokio. ([A11](A11-async-dan-konkurensi.md))

**rust-analyzer**: ekstensi editor yang memberi pemeriksaan error, tipe, dan
navigasi kode Rust. ([A1](A01-persiapan.md))

**rustfmt**: alat perapi format kode Rust, dijalankan lewat `cargo fmt`.
([A1](A01-persiapan.md))

**rustup**: program untuk memasang dan memperbarui Rust.
([A1](A01-persiapan.md))

## S

**`SameSite`**: atribut cookie yang membatasi pengirimannya dari situs lain;
salah satu pertahanan terhadap CSRF. ([B2](B02-login.md))

**scope**: wilayah kode tempat sebuah variabel berlaku, biasanya satu blok
`{ }`. ([A4](A04-ownership.md))

**`Send`**: trait penanda untuk tipe yang aman dipindahkan ke thread lain.
Semua yang dipegang tugas tokio melewati `.await` harus `Send`; `MutexGuard` dan
`Rc` tidak. ([A11](A11-async-dan-konkurensi.md))

**serde**: crate untuk mengubah data Rust dari dan ke format lain (form, JSON).
`#[derive(Deserialize)]` dipakai untuk membaca form.

**sesi** (*session*): catatan di server bahwa seorang pengguna sudah login,
ditautkan lewat cookie. ([A13](A13-dasar-web.md), [B2](B02-login.md))

**shadowing**: membuat variabel baru dengan nama yang sama dengan variabel
sebelumnya. ([A2](A02-variabel-dan-tipe.md))

**slice**: pinjaman atas sebagian data berurutan, misalnya `&str` atau `&[i64]`.
([A4](A04-ownership.md))

**`spawn`**: memulai tugas baru yang berjalan bersamaan. `spawn_blocking`
memulainya di thread khusus pekerjaan berat. ([A11](A11-async-dan-konkurensi.md))

**SQL injection**: serangan yang menyisipkan perintah SQL lewat input pengguna.
Dicegah dengan bind parameter. ([A13](A13-dasar-web.md), [B3](B03-produk.md))

**sqlx**: crate untuk mengakses database dari Rust secara async.
([B1](B01-fondasi.md))

**stack**: bagian memori untuk variabel lokal berukuran tetap. Sangat cepat, dan
otomatis dibebaskan saat fungsinya selesai. ([A4](A04-ownership.md))

**statement**: kode yang menjalankan perintah tanpa menghasilkan nilai, biasanya
diakhiri titik koma. ([A3](A03-fungsi-dan-alur.md))

**`'static`**: lifetime yang berlaku selama program berjalan, misalnya literal
teks. ([A10](A10-lifetime.md))

**struct**: tipe buatan sendiri yang mengelompokkan beberapa data bernama.
([A5](A05-struct-dan-enum.md))

**`Sync`**: trait penanda untuk tipe yang aman dipakai bersama dari banyak
thread lewat `&T`. ([A11](A11-async-dan-konkurensi.md))

## T

**tag** (Git): nama tetap untuk satu commit, misalnya `tahap-3`.
([README](README.md))

**tes integrasi**: tes di folder `tests/` yang memakai pustaka dari luar, seperti
pengguna sungguhan. ([A12](A12-tes.md))

**tes unit**: tes kecil untuk satu fungsi, ditulis di modul `#[cfg(test)]`.
([A12](A12-tes.md))

**thiserror**: crate untuk membuat tipe error sendiri dengan sedikit kode.
([A6](A06-error.md))

**`TIMESTAMPTZ`**: tipe waktu PostgreSQL yang menyimpan titik waktu mutlak (UTC).
([B6](B06-laporan.md))

**tokio**: runtime async yang paling umum di Rust.
([A11](A11-async-dan-konkurensi.md))

**trait**: daftar kemampuan (method) yang bisa dimiliki banyak tipe.
([A8](A08-trait-dan-generic.md))

**trait bound**: syarat trait pada generic, misalnya `T: PartialOrd`. Bisa
ditulis di `<T: ...>`, sebagai `impl Trait`, atau di klausa `where`.
([A8](A08-trait-dan-generic.md))

**transaksi database**: sekumpulan perintah SQL yang berhasil semua atau batal
semua. Di sqlx dimulai dengan `begin()` dan diakhiri `commit()`.
([A13](A13-dasar-web.md), [B5](B05-kasir.md))

**tuple**: beberapa nilai berbeda tipe dalam satu ikatan, misalnya
`("Teh", 5_000)`. ([A2](A02-variabel-dan-tipe.md))

**turbofish**: penulisan `::<Tipe>` untuk menyebut tipe generic secara
eksplisit, misalnya `"5".parse::<i32>()`. ([A6](A06-error.md))

**type inference**: kemampuan compiler menebak tipe variabel dari cara
pemakaiannya. ([A2](A02-variabel-dan-tipe.md))

## U

**unit `()`**: tipe yang berarti "tidak ada nilai", hasil fungsi tanpa nilai
kembali. ([A3](A03-fungsi-dan-alur.md))

**`unwrap`**: mengambil nilai dari `Option` atau `Result`, dan panic jika tidak
ada. Dihindari di kode aplikasi. ([A6](A06-error.md))

**UTC**: zona waktu acuan dunia. Waktu disimpan dalam UTC dan ditampilkan dalam
zona toko. ([B6](B06-laporan.md))

## W

**`where`**: klausa untuk menulis trait bound di bawah tanda tangan fungsi,
agar tetap mudah dibaca saat syaratnya panjang. ([A8](A08-trait-dan-generic.md))

**workspace**: kumpulan beberapa crate yang dikompilasi bersama. `latihan-rust/`
punya `[workspace]` kosong agar berdiri sendiri. ([A9](A09-modul-dan-crate.md))

## X

**XSS** (*cross-site scripting*): serangan yang menyisipkan script ke halaman
lewat input pengguna. Askama meng-*escape* semua nilai, dan CSP membatasi script
yang boleh jalan. ([B7](B07-keamanan.md))
