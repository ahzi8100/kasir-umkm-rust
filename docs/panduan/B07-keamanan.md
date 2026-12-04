# B7 — Pengerasan kualitas dan keamanan (tag `tahap-7`)

Fiturnya sudah lengkap. Tahap ini tidak menambah halaman. Yang ditambahkan adalah
perlindungan: header keamanan, pembatas login, batas ukuran dan waktu request,
halaman error untuk semua jenis kegagalan, dan tes yang memastikan setiap rute
hanya bisa dibuka oleh peran yang berhak.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-7
cargo run
curl -I http://localhost:3000/login
```

Hasil `curl -I` memuat tiga header baru:

```text
content-security-policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; form-action 'self'
x-content-type-options: nosniff
referrer-policy: same-origin
```

Coba juga:

- Login dengan password salah 5 kali. Percobaan ke-6 ditolak dengan pesan
  "Terlalu banyak percobaan, coba lagi nanti", walaupun password-nya benar.
- Buka `/transaksi/abc` atau `/static/tidak-ada.css`. Hasilnya halaman error
  berbahasa Indonesia, bukan teks Inggris polos.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| `Arc<T>`: satu data dipakai bersama oleh banyak pemilik | `AppState::batas_login` | [A11](A11-async-dan-konkurensi.md) |
| `Mutex<T>`: hanya satu thread yang boleh mengubah data pada satu waktu | `BatasLogin::gagal` | [A11](A11-async-dan-konkurensi.md) |
| Middleware sebagai `Layer` dan `Service` (tower) | `routes::router` | [A8](A08-trait-dan-generic.md) |
| `HashMap::entry` dan `Vec::retain` | `BatasLogin::izinkan` | [A7](A07-koleksi-dan-iterator.md) |
| Tes berbasis tabel | `tests/akses.rs` | [A12](A12-tes.md) |
| `const` dan pattern matching dengan konstanta | `STATUS_TIMEOUT` di `penolakan_luar` | [A5](A05-struct-dan-enum.md) |

## Langkah membangun ulang

### 1. Middleware adalah lapisan di sekeliling router

Di tower, *Service* adalah sesuatu yang menerima request dan mengembalikan
respons. Handler axum adalah service. *Layer* adalah pembungkus: ia menerima
service lalu mengembalikan service baru yang mengerjakan sesuatu sebelum atau
sesudah service di dalamnya. Pembungkusnya bisa ditumpuk seperti bawang.

```rust
// src/routes/mod.rs
    // Setiap `.layer(...)` membungkus semua yang sudah ada sebelumnya, jadi layer
    // terakhir adalah yang paling luar. Urutan dari dalam ke luar:
    //
    // 1. cek Origin          menolak POST dari situs lain
    // 2. batas body 64 KB    menolak request yang terlalu besar (413)
    // 3. timeout 30 detik    menghentikan handler yang terlalu lama (503)
    // 4. penampil error      mengubah error dari 1–3 dan dari handler menjadi
    //                        halaman ramah atau partial htmx
    // 5. header keamanan     ikut terpasang di halaman error
    // 6. trace               mencatat semuanya, termasuk durasi total
    router
        .layer(middleware::from_fn_with_state(
            state.clone(),
            autentikasi::cek_origin,
        ))
        .layer(RequestBodyLimitLayer::new(MAKS_BODY))
        .layer(TimeoutLayer::with_status_code(
            error::STATUS_TIMEOUT,
            BATAS_WAKTU,
        ))
        .layer(middleware::from_fn(error::tampilkan_error))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        // ... X-Content-Type-Options dan Referrer-Policy dengan cara yang sama
        .layer(trace)
        .with_state(state)
```

Urutan di sini penting:

- Header keamanan berada **di luar** penampil error, sehingga halaman error juga
  mendapat header itu.
- Batas body dan timeout berada **di dalam** penampil error, sehingga 413 dan
  timeout yang mereka buat bisa diubah menjadi halaman ramah.

`RequestBodyLimitLayer`, `TimeoutLayer`, dan `SetResponseHeaderLayer` datang dari
crate `tower-http`. Kita tidak menulis layer sendiri; cukup menyusunnya.

### 2. Content-Security-Policy

```rust
// src/routes/mod.rs
pub const CSP: &str = "default-src 'self'; script-src 'self'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
frame-ancestors 'none'; form-action 'self'";
```

CSP memberi tahu browser dari mana saja halaman boleh memuat sesuatu:

- `script-src 'self'`: hanya file JavaScript dari server ini. Skrip inline,
  misalnya `<script>...</script>` atau `onclick="..."`, ditolak browser. Jika ada
  celah XSS yang lolos dari escaping Askama, skrip sisipan penyerang tetap tidak
  jalan.
- `style-src 'unsafe-inline'`: atribut `style` diizinkan, karena batang grafik
  dasbor memakai `style="width: 40%"` dan htmx menyisipkan gaya indikatornya.
- `frame-ancestors 'none'`: halaman tidak boleh dimuat di dalam `<iframe>` situs
  lain (melindungi dari *clickjacking*).
- `form-action 'self'`: form hanya boleh dikirim ke server ini.

Inilah alasan aturan "tanpa JavaScript inline" sejak Tahap 1. Seandainya ada satu
`onclick` di template, CSP ini akan merusak tombol itu.

Backslash di akhir baris adalah *line continuation* string Rust: baris baru dan
spasi di awal baris berikutnya dibuang, jadi hasilnya satu baris panjang.

### 3. Pembatas login dengan `Arc<Mutex<...>>`

Masalahnya: banyak request berjalan bersamaan di banyak thread, dan semuanya harus
melihat serta mengubah **satu** catatan percobaan login yang sama.

```rust
// src/services/batas_login.rs
type CatatanGagal = HashMap<String, Vec<DateTime<Utc>>>;

#[derive(Debug, Default)]
pub struct BatasLogin {
    /// Waktu percobaan login yang belum berhasil, per username (huruf kecil).
    gagal: Mutex<CatatanGagal>,
}
```

```rust
// src/state.rs
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub batas_login: Arc<BatasLogin>,
}
```

Dua alat bekerja sama:

- **`Arc`** (*atomically reference counted*): axum meng-clone `AppState` untuk
  setiap request. Clone sebuah `Arc` tidak menyalin isinya, hanya menambah
  penghitung. Semua clone menunjuk ke `BatasLogin` yang sama.
- **`Mutex`** (*mutual exclusion*): `Arc` hanya memberi akses baca bersama. Untuk
  mengubah isi, kita mengunci `Mutex`; thread lain yang ingin mengunci harus
  menunggu sampai kunci dilepas.

```rust
// src/services/batas_login.rs
fn catatan(&self) -> MutexGuard<'_, CatatanGagal> {
    self.gagal.lock().unwrap_or_else(PoisonError::into_inner)
}
```

`lock()` mengembalikan `Result`. Hasilnya `Err` hanya jika thread lain panic
saat memegang kunci (Mutex menjadi *poisoned*). Kita tetap memakai datanya
(`into_inner`), karena paling buruk satu catatan hilang. Dengan begitu tidak ada
`unwrap()`.

`MutexGuard` adalah tanda bahwa kita sedang memegang kunci. Kunci dilepas
otomatis saat guard keluar dari scope. Tidak ada `unlock()` yang bisa terlupa.

Fungsi intinya memeriksa dan mencatat dalam **satu** kali mengunci:

```rust
// src/services/batas_login.rs
pub fn izinkan(&self, username: &str, sekarang: DateTime<Utc>) -> bool {
    let batas = Self::batas_lama(sekarang);
    let mut catatan = self.catatan();
    let waktu = catatan.entry(Self::kunci(username)).or_default();
    waktu.retain(|w| *w > batas);
    if waktu.len() >= MAKS_GAGAL {
        return false;
    }
    waktu.push(sekarang);
    true
}
```

- `entry(..).or_default()` mengambil `Vec` milik username itu, atau membuat `Vec`
  kosong jika belum ada.
- `retain` membuang waktu yang sudah lewat 15 menit.
- Percobaan dicatat **sebelum** password diperiksa. Jika login berhasil, handler
  memanggil `reset` yang menghapus catatan itu.

Mengapa tidak "periksa dulu, catat setelah password ternyata salah"? Karena
memeriksa password dengan argon2 butuh waktu. Jika 20 request datang bersamaan,
semuanya lolos pemeriksaan sebelum satu pun selesai dan tercatat gagal. Tes unit
`percobaan_bersamaan_tetap_dibatasi` membuktikan versi kita aman: dari 20 thread,
tepat 5 yang diizinkan.

Handler login memakainya seperti ini:

```rust
// src/routes/auth.rs
    if !state.batas_login.izinkan(&form.username, sekarang) {
        tracing::warn!(username = %form.username.trim(), "login diblokir sementara");
        let html = render(&HalamanLogin {
            layout: Layout::tamu("Masuk"),
            username: form.username,
            error: Some(PESAN_TERBLOKIR.to_string()),
        })?;
        return Ok((StatusCode::TOO_MANY_REQUESTS, html).into_response());
    }
```

Catatan disimpan di memori, bukan di database. Untuk satu server ini cukup.
Catatan hilang saat restart, dan itu tidak masalah. Supaya memori tidak terus
bertambah, tugas latar di `main.rs` memanggil `bersihkan` setiap jam.

### 4. Batas ukuran dan waktu request

```rust
// src/routes/mod.rs
pub const MAKS_BODY: usize = 64 * 1024;
pub const BATAS_WAKTU: Duration = Duration::from_secs(30);
```

- Tanpa batas body, orang bisa mengirim form 1 GB dan menghabiskan memori server.
  `RequestBodyLimitLayer` langsung menolak request dengan `Content-Length` di atas
  64 KB. Jika `Content-Length` tidak ada, body dihentikan saat dibaca melewati
  batas.
- `TimeoutLayer` menghentikan handler yang berjalan lebih dari 30 detik. Future
  handler di-*drop*; transaksi database yang belum di-commit otomatis di-rollback
  oleh sqlx.

Mengapa timeout memakai status 503, bukan 408 *Request Timeout*? 408 berarti
"klien terlalu lama mengirim request". Chrome yang menerima 408 di koneksi
keep-alive mengirim ulang request itu, termasuk POST. Di sini yang lambat adalah
handler, jadi 503 lebih jujur dan tidak memicu pengiriman ulang.

```rust
// src/error.rs
pub const STATUS_TIMEOUT: StatusCode = StatusCode::SERVICE_UNAVAILABLE;
```

### 5. Halaman ramah untuk error yang tidak lewat `AppError`

Sejak Tahap 1, error dari handler (`AppError`) sudah menjadi halaman ramah. Tetapi
ada error yang dibuat sebelum handler berjalan:

- extractor `Path<i64>` menolak `/transaksi/abc` (400),
- metode salah, misalnya POST ke `/dasbor` (405),
- body terlalu besar (413) dan timeout,
- file statis yang tidak ada (404 dari `ServeDir`).

Respons seperti itu berupa teks Inggris atau kosong. Middleware `tampilkan_error`
kini juga mengenalinya:

```rust
// src/error.rs
fn penolakan_luar(respons: &Response) -> Option<&'static str> {
    let content_type = respons
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|nilai| nilai.to_str().ok());
    if content_type.is_some_and(|ct| ct.starts_with("text/html")) {
        return None;
    }
    match respons.status() {
        StatusCode::BAD_REQUEST
        | StatusCode::UNPROCESSABLE_ENTITY
        | StatusCode::UNSUPPORTED_MEDIA_TYPE => Some("Data yang dikirim tidak valid."),
        StatusCode::NOT_FOUND => Some("Halaman atau data yang dicari tidak ditemukan."),
        StatusCode::METHOD_NOT_ALLOWED => Some("Alamat ini tidak menerima permintaan seperti itu."),
        StatusCode::PAYLOAD_TOO_LARGE => Some("Data yang dikirim terlalu besar."),
        // Respons timeout tidak punya body maupun Content-Type. `/health` yang
        // membalas 503 membawa teks, jadi tidak ikut diubah.
        STATUS_TIMEOUT if content_type.is_none() => {
            Some("Permintaan terlalu lama diproses. Silakan coba lagi.")
        }
        _ => None,
    }
}
```

- Respons HTML dibiarkan. Halaman login gagal (HTML, status 422) tidak ikut
  diubah.
- `STATUS_TIMEOUT if ...` adalah *match guard*: cabang ini hanya cocok jika
  statusnya 503 **dan** kondisinya benar. Konstanta bisa dipakai sebagai pola
  `match`.

### 6. Tes matriks hak akses: satu tabel, satu perulangan

Ada 47 kombinasi metode dan path, dan tiga peran. Menulis 141 fungsi tes satu per
satu melelahkan dan mudah ada yang terlewat. Tes berbasis tabel memisahkan
**data** dari **logika** pemeriksaan:

```rust
// tests/akses.rs
fn daftar_rute(d: &Data) -> Vec<Rute> {
    use Akses::*;
    // ...
    vec![
        get_("/health", Publik),
        get_("/", Semua),
        get_("/pengguna", Pemilik),
        post_(format!("/pengguna/{u}/aktif"), "aktif=true", Pemilik),
        // ... semua rute bagian 9
    ]
}

fn harapan(akses: Akses, sebagai: Sebagai) -> Hasil {
    match (akses, sebagai) {
        (Akses::Publik, _) => Hasil::Diizinkan,
        (_, Sebagai::Tamu) => Hasil::KeLogin,
        (Akses::Pemilik, Sebagai::Kasir) => Hasil::Ditolak,
        _ => Hasil::Diizinkan,
    }
}
```

Aturan aksesnya cukup empat baris `match` atas *tuple* `(akses, sebagai)`.
Perulangan di tes mengirim setiap request, menggolongkan hasilnya, lalu
mengumpulkan **semua** kegagalan sebelum `assert!`. Jika ada tiga rute yang
salah, ketiganya terlihat sekaligus.

Detail yang membuat tes ini dapat dipercaya:

- "Diizinkan" juga berarti statusnya bukan 404, 405, atau 500. Rute yang lupa
  didaftarkan akan ketahuan.
- `/logout` juga membalas 303 ke `/login`. Bedanya, logout mengirim `Set-Cookie`
  untuk menghapus cookie, sedangkan penolakan tamu tidak. `golongkan` memakai
  perbedaan itu.
- Setiap request memakai sesi baru yang dibuat langsung lewat
  `services::auth::buat_sesi`, tanpa argon2, sehingga tes cepat dan `/logout`
  tidak merusak baris berikutnya.
- Rute yang menghapus data (batal transaksi, hapus kategori) diletakkan di akhir
  daftar.

Menambah rute baru di masa depan cukup dengan menambah satu baris.

## Kesalahan umum

- **Tombol tidak bereaksi setelah CSP dipasang**: ada JavaScript inline. Buka
  console browser; pesannya "Refused to execute inline script". Pindahkan kodenya
  ke `static/app.js`.
- **Halaman error tanpa header keamanan**: `SetResponseHeaderLayer` dipasang di
  dalam (sebelum) `tampilkan_error`. Header dari layer dalam hilang saat penampil
  error membuat respons baru. Pasang header di luar penampil error.
- **`` use of deprecated associated function `TimeoutLayer::new` ``**: sejak
  `tower-http` 0.6.7, pakai `TimeoutLayer::with_status_code(status, durasi)`.
- **Tes berhenti selamanya (deadlock)**: memanggil `self.catatan()` dua kali
  dalam satu fungsi. Guard pertama masih memegang kunci, dan `Mutex` standar tidak
  bisa dikunci ulang oleh thread yang sama. Ambil guard sekali, lalu pakai
  variabel itu.
- **`future cannot be sent between threads safely` dengan catatan tentang
  `MutexGuard`**: guard dipegang melewati `.await` di handler async. Selesaikan pekerjaan dengan `Mutex` dalam
  fungsi biasa (bukan `async`), seperti `izinkan`, lalu baru `.await`.

## Latihan pengembangan

Tambahkan header `Permissions-Policy: camera=(), microphone=(), geolocation=()`
agar halaman tidak bisa meminta akses kamera, mikrofon, atau lokasi.

Petunjuk:

1. Tambahkan satu `.layer(SetResponseHeaderLayer::overriding(...))` di
   `src/routes/mod.rs`, di sebelah header keamanan lain. Nama header-nya tidak ada
   di `axum::http::header`, jadi pakai
   `HeaderName::from_static("permissions-policy")`.
2. Tambahkan pemeriksaannya di `cek_header_keamanan` di `tests/keamanan.rs`:

```rust
assert_eq!(
    respons.header("permissions-policy"),
    Some("camera=(), microphone=(), geolocation=()"),
    "{konteks}"
);
```

3. Jalankan `cargo test --test keamanan`. Tes `header_keamanan_di_semua_jenis_respons`
   memastikan header itu ada di halaman, file statis, redirect, dan halaman error.

## Titik periksa

```bash
git diff tahap-6 tahap-7 --stat
git diff tahap-6 tahap-7 -- src/routes/mod.rs src/error.rs src/services/batas_login.rs
```
