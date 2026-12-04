# B2 — Pengguna, login, dan hak akses (tag `tahap-2`)

Di tahap ini aplikasi mulai tahu siapa penggunanya. Hanya akun terdaftar yang
bisa masuk, pemilik dan kasir melihat menu berbeda, dan setiap handler bisa
meminta "pengguna yang sedang login" cukup dengan menambah satu parameter.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-2
cargo run
```

1. Saat start pertama dengan database kosong, log menampilkan peringatan
   `akun pemilik pertama dibuat dari .env`. Start berikutnya tidak membuatnya lagi.
2. `http://localhost:3000` mengarah ke `/login`. Masuk dengan `PEMILIK_USERNAME`
   dan `PEMILIK_PASSWORD` dari `.env` → diarahkan ke `/dasbor`.
3. Buka **Pengguna** → **Tambah pengguna**, buat akun kasir.
4. Di jendela privat, login sebagai kasir → diarahkan ke `/kasir`. Buka
   `/pengguna` → halaman 403.
5. Sebagai pemilik, nonaktifkan kasir itu. Refresh jendela kasir → kembali ke login.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Enum dan `match` | `Peran`, `login()` | [A5](A05-struct-dan-enum.md), [A3](A03-fungsi-dan-alur.md) |
| `Option` | `pengguna_dari_token` → `Option<PenggunaLogin>` | [A5](A05-struct-dan-enum.md) |
| Trait dan implementasinya | `FromRequestParts`, `FromStr`, `TryFrom`, `Display` | [A8](A08-trait-dan-generic.md) |
| Closure dan `spawn_blocking` | `hash_password` | [A7](A07-koleksi-dan-iterator.md), [A11](A11-async-dan-konkurensi.md) |
| Ownership saat data pindah thread (`move`) | `hash_password(password: String)` | [A4](A04-ownership.md) |
| `tokio::spawn` | `bersihkan_sesi_berkala` di `main.rs` | [A11](A11-async-dan-konkurensi.md) |
| Newtype | `Pemilik(pub PenggunaLogin)`, `ErrorForm` | [A5](A05-struct-dan-enum.md) |

## Langkah membangun ulang

### 1. Dependency dan migrasi

```bash
cargo add argon2
cargo add axum-extra -F cookie
```

Tambahkan di `Cargo.toml` agar hashing argon2 tidak lambat saat pengembangan:

```toml
[profile.dev.package.argon2]
opt-level = 3

[profile.dev.package.blake2]
opt-level = 3
```

Buat `migrations/0002_pengguna_sesi.sql` (tabel `pengguna` dan `sesi`, salin dari
bagian 7 dokumen perancangan). Jangan mengubah `0001`; migrasi yang sudah pernah
dijalankan tidak boleh diubah.

### 2. Enum `Peran` yang tersimpan sebagai `TEXT`

Kolom `peran` bertipe `TEXT` dengan `CHECK`. Di Rust kita mau enum, supaya
compiler memaksa kita menangani setiap peran. Jembatannya adalah `TryFrom<String>`:

```rust
// src/models/pengguna.rs
impl FromStr for Peran {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        match teks {
            "pemilik" => Ok(Peran::Pemilik),
            "kasir" => Ok(Peran::Kasir),
            lain => Err(NilaiTidakDikenal(lain.to_string())),
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PenggunaLogin {
    pub id: i64,
    pub username: String,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub peran: Peran,
}
```

`#[sqlx(try_from = "String")]` berarti: baca kolom sebagai `String`, lalu ubah
dengan `Peran::try_from`. Saat menulis ke database, kita kirim `peran.as_str()`.

### 3. Password dengan argon2 di `spawn_blocking`

```rust
// src/services/auth.rs
pub async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|e| AppError::Internal(format!("gagal membuat hash password: {e}")))
    })
    .await
    .map_err(|e| AppError::Internal(format!("tugas hash password gagal: {e}")))?
}
```

- argon2 **sengaja** lambat supaya penyerang yang mencuri database butuh waktu
  sangat lama untuk menebak password. Kalau dijalankan langsung di fungsi async,
  thread tokio ikut tertahan dan request lain menunggu. `spawn_blocking`
  memindahkan pekerjaan ke thread khusus.
- Closure `move || { ... }` dijalankan di thread lain yang bisa hidup lebih lama
  dari pemanggilnya. Karena itu closure harus **memiliki** datanya: parameter
  bertipe `String`, bukan `&str`. Coba ganti dengan `&str`; compiler akan menolak
  dengan pesan `borrowed data escapes outside of function`.
- Ada dua `?`/`map_err`: satu untuk error hashing, satu lagi untuk error tugas
  (misalnya thread panik). `.await` pada `spawn_blocking` menghasilkan
  `Result<Result<String, AppError>, JoinError>`.

### 4. Token sesi: acak di cookie, hash di database

```rust
// src/services/auth.rs
pub fn buat_token() -> String {
    let mut byte = [0u8; 32];
    rand::fill(&mut byte[..]);
    hex::encode(byte)
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
```

Jika tabel `sesi` bocor, isinya hanya hash. Hash tidak bisa dibalik menjadi token,
jadi tidak bisa dipakai sebagai cookie.

### 5. Login yang tidak membocorkan username

```rust
// src/services/auth.rs
// Verifikasi tetap dijalankan walaupun username tidak ada.
let hash = match &baris {
    Some(b) => b.password_hash.clone(),
    None => HASH_TIRUAN.to_string(),
};
let password_benar = verifikasi_password(password.to_string(), hash).await?;

let baris = match baris {
    Some(b) if password_benar && b.aktif => b,
    _ => return Err(AppError::Validasi(PESAN_LOGIN_GAGAL.to_string())),
};
```

Tanpa hash tiruan, login dengan username yang tidak ada akan selesai jauh lebih
cepat, dan penyerang bisa menebak username mana yang terdaftar dari waktu respons.
Perhatikan juga *match guard* `Some(b) if ...`: satu cabang menangani "password
salah", "akun nonaktif", dan "username tidak ada" sekaligus dengan pesan yang sama.

### 6. Extractor `PenggunaLogin` dan `Pemilik`

Extractor adalah tipe yang bisa dibuat axum dari request. Kita mengajari axum cara
membuat `PenggunaLogin` dengan mengimplementasikan `FromRequestParts`:

```rust
// src/auth/mod.rs
impl FromRequestParts<AppState> for PenggunaLogin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(pengguna) = parts.extensions.get::<PenggunaLogin>() {
            return Ok(pengguna.clone());
        }

        let jar = CookieJar::from_headers(&parts.headers);
        let token = token_dari_cookie(&jar).ok_or(AppError::BelumLogin)?;
        let pengguna = services::auth::pengguna_dari_token(&state.db, &token, Utc::now())
            .await?
            .ok_or(AppError::BelumLogin)?;

        parts.extensions.insert(pengguna.clone());
        Ok(pengguna)
    }
}
```

Hasilnya, handler cukup menulis parameter ini untuk menolak tamu:

```rust
// src/routes/kasir.rs
pub async fn layar(pengguna: PenggunaLogin) -> Result<impl IntoResponse, AppError> {
```

`Pemilik` adalah *newtype* yang memanggil extractor `PenggunaLogin` lalu memeriksa
peran. Handler `daftar(Pemilik(pemilik): Pemilik, ...)` memakai *pattern* di
parameter untuk langsung membuka bungkusnya.

Sejak axum 0.8 kita cukup menulis `async fn` di dalam `impl`, tanpa makro
`#[async_trait]`.

### 7. Cookie dan middleware Origin

`cookie_sesi()` di `src/auth/mod.rs` membuat cookie `HttpOnly`, `SameSite=Lax`,
`Path=/`, dan `Secure` jika `COOKIE_SECURE=true`. Middleware `cek_origin` menolak
POST yang header `Origin`-nya bukan `BASE_URL`, sebagai lapisan tambahan melawan
CSRF. Middleware ini dipasang di dalam `tampilkan_error`, supaya `AppError::Terlarang`
yang dihasilkannya ikut diubah menjadi halaman 403 yang ramah.

### 8. Form, validasi, dan macro Askama

Setiap form punya struct `...Form` berisi `String`, lalu method `validasi()`
mengembalikan data bersih atau `Vec<ErrorField>`:

```rust
// src/routes/pengguna.rs
let username = validasi::username(&self.username)
    .map_err(|p| error.push(ErrorField::baru("username", p)))
    .ok();
```

`.map_err(...).ok()` mencatat error lalu mengubah hasilnya menjadi `Option`.
Semua field tetap diperiksa, sehingga pengguna melihat semua kesalahan sekaligus.
Di akhir, `match (username, nama, password, peran)` hanya berhasil jika semuanya
`Some`.

Di template, macro `field` menampilkan label, input, dan pesan error. Askama 0.16
mewajibkan `{% endcall %}`:

```html
<!-- templates/pengguna/form.html -->
{% call m::field("Nama", "nama", form.nama, error.untuk("nama")) %}{% endcall %}
```

### 9. Aksi per baris dengan htmx

Tombol Nonaktifkan adalah form kecil yang bekerja dengan atau tanpa JavaScript:

```html
<!-- templates/pengguna/_baris.html -->
<form method="post" action="/pengguna/{{ p.id }}/aktif"
      hx-post="/pengguna/{{ p.id }}/aktif" hx-target="closest tr" hx-swap="outerHTML"
      {% if p.aktif %}hx-confirm="Nonaktifkan akun {{ p.username }}? ..."{% endif %}>
```

Handler memeriksa `adalah_htmx(&headers)`: request htmx dibalas `_baris.html`
saja, form biasa dibalas redirect 303. `_baris.html` juga di-include oleh
`daftar.html` di dalam `{% for p in pengguna %}`, jadi tampilannya selalu sama.

### 10. Bootstrap dan tugas latar

`main.rs` memanggil `services::auth::bootstrap_pemilik` setelah migrasi, lalu
menjalankan `tokio::spawn(bersihkan_sesi_berkala(db.clone()))`. Pool di-clone
karena tugas latar harus memiliki salinannya sendiri.

## Kesalahan umum

- **`borrowed data escapes outside of function`** di `spawn_blocking`: closure
  meminjam `&str` milik pemanggil. Terima `String` dan pakai `move`.
- **`the trait bound PenggunaLogin: FromRequestParts<...> is not satisfied`**:
  `impl` ditulis untuk state yang berbeda (`FromRequestParts<S>` generik) atau
  modul `auth` belum didaftarkan di `lib.rs`.
- **Extractor `Form` bukan parameter terakhir**: `Form` membaca body, jadi harus
  paling akhir. Error-nya panjang dan menyebut `Handler<_, _>` tidak terpenuhi.
- **`expected endcall to terminate call node`**: tambahkan `{% endcall %}`.
- **Login selalu gagal di tes**: argon2 di build debug sangat lambat dan bisa
  terlihat seperti macet; pastikan `[profile.dev.package.argon2]` sudah ada.
- **`cannot find type PasswordHasher`**: impor trait-nya:
  `use argon2::password_hash::{PasswordHasher, PasswordVerifier};`. Method trait
  hanya bisa dipanggil jika trait-nya di-`use`.

## Latihan pengembangan

Tampilkan kapan sebuah akun dibuat di tabel pengguna, dalam zona waktu toko.

Petunjuk:

1. `Pengguna` sudah punya `dibuat_pada: DateTime<Utc>`. Template butuh
   `DateTime<Tz>`. Tambahkan method di `impl Pengguna`:
   `pub fn dibuat_lokal(&self, zona: Tz) -> DateTime<Tz>` yang memakai
   `crate::util::waktu::ke_zona_toko`.
2. Tambahkan field `zona: Tz` ke `HalamanDaftarPengguna` dan `BarisPengguna`, isi
   dengan `state.config.zona_waktu`.
3. Di `_baris.html`, tambahkan kolom `{{ p.dibuat_lokal(*zona)|tanggal }}` (jangan
   lupa `use crate::views::filters;` di `routes/pengguna.rs`).
4. Tes di `tests/pengguna.rs`:

```rust
#[sqlx::test]
async fn daftar_pengguna_menampilkan_tanggal_dibuat(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let respons = kirim(&app, get_dengan("/pengguna", &cookie)).await;
    let tahun = chrono::Utc::now().format("%Y").to_string();
    assert!(respons.body.contains(&tahun));
}
```

## Titik periksa

```bash
git diff tahap-1 tahap-2 --stat
git diff tahap-1 tahap-2 -- src/auth src/services
```
