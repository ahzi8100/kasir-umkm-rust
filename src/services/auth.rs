//! Password, login, dan sesi (bagian 8.6 dokumen perancangan).
//!
//! Cookie `sesi` berisi token acak 32 byte dalam bentuk hex. Database hanya
//! menyimpan hash SHA-256 token itu, sehingga orang yang bisa membaca tabel
//! `sesi` tetap tidak bisa memakai sesi orang lain.

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use chrono::{DateTime, TimeDelta, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::{PenggunaLogin, Peran};
use crate::services::pengguna::{self, PenggunaBaru};
use crate::util::validasi;

/// Pesan yang sama untuk semua kegagalan login, supaya penyerang tidak bisa
/// menebak username mana yang terdaftar.
pub const PESAN_LOGIN_GAGAL: &str = "Username atau password salah";

/// Hash argon2 dari teks acak yang tidak pernah dipakai sebagai password.
///
/// Jika username tidak ada, password tetap diverifikasi terhadap hash ini,
/// supaya waktu respons login gagal selalu kira-kira sama.
const HASH_TIRUAN: &str = "$argon2id$v=19$m=19456,t=2,p=1$QW8FrurDQPsatlYV5dcGgw$9iSOxHlU4rQQQKmyeM7ciBLcu8Z7AjH7Mo8IZJP6OtM";

/// Membuat hash argon2 (string PHC) dari password.
///
/// Hashing argon2 sengaja berat untuk CPU. Jika dijalankan langsung di dalam
/// fungsi async, satu thread tokio akan sibuk dan request lain ikut tertahan.
/// `spawn_blocking` memindahkannya ke thread khusus pekerjaan berat.
/// `password` diterima sebagai `String` (bukan `&str`) karena closure di thread
/// lain harus *memiliki* datanya sendiri (`move`).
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

/// Memeriksa password terhadap hash argon2. `Ok(false)` berarti password salah.
pub async fn verifikasi_password(password: String, hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .verify_password(password.as_bytes(), hash.as_str())
            .is_ok()
    })
    .await
    .map_err(|e| AppError::Internal(format!("tugas verifikasi password gagal: {e}")))
}

/// Token acak 32 byte dalam bentuk hex (64 karakter), untuk cookie `sesi`.
pub fn buat_token() -> String {
    let mut byte = [0u8; 32];
    // `rand::fill` memakai generator acak yang aman untuk kriptografi
    // (ThreadRng, yang diisi ulang dari sumber acak sistem operasi).
    rand::fill(&mut byte[..]);
    hex::encode(byte)
}

/// Hash SHA-256 token dalam bentuk hex; inilah yang disimpan di tabel `sesi`.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Hasil login yang berhasil.
pub struct SesiBaru {
    /// Token mentah untuk cookie. Jangan pernah ditulis ke log.
    pub token: String,
    pub pengguna: PenggunaLogin,
}

#[derive(sqlx::FromRow)]
struct BarisLogin {
    id: i64,
    username: String,
    nama: String,
    #[sqlx(try_from = "String")]
    peran: Peran,
    aktif: bool,
    password_hash: String,
}

/// Memeriksa username dan password, lalu membuat sesi baru.
pub async fn login(
    db: &PgPool,
    username: &str,
    password: &str,
    sekarang: DateTime<Utc>,
    lama_sesi_jam: i64,
) -> Result<SesiBaru, AppError> {
    let username = username.trim().to_lowercase();
    let baris = sqlx::query_as::<_, BarisLogin>(
        "SELECT id, username, nama, peran, aktif, password_hash FROM pengguna WHERE username = $1",
    )
    .bind(&username)
    .fetch_optional(db)
    .await?;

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

    let token = buat_sesi(db, baris.id, sekarang, lama_sesi_jam).await?;
    Ok(SesiBaru {
        token,
        pengguna: PenggunaLogin {
            id: baris.id,
            username: baris.username,
            nama: baris.nama,
            peran: baris.peran,
        },
    })
}

/// Membuat baris sesi baru dan mengembalikan token mentahnya.
pub async fn buat_sesi(
    db: &PgPool,
    pengguna_id: i64,
    sekarang: DateTime<Utc>,
    lama_sesi_jam: i64,
) -> Result<String, AppError> {
    let token = buat_token();
    let kedaluwarsa = sekarang + TimeDelta::hours(lama_sesi_jam);
    sqlx::query(
        "INSERT INTO sesi (token_hash, pengguna_id, kedaluwarsa_pada, dibuat_pada)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(hash_token(&token))
    .bind(pengguna_id)
    .bind(kedaluwarsa)
    .bind(sekarang)
    .execute(db)
    .await?;
    Ok(token)
}

/// Mencari pengguna pemilik token. `None` jika token tidak dikenal, sesinya
/// kedaluwarsa, atau penggunanya nonaktif.
pub async fn pengguna_dari_token(
    db: &PgPool,
    token: &str,
    sekarang: DateTime<Utc>,
) -> Result<Option<PenggunaLogin>, AppError> {
    let pengguna = sqlx::query_as::<_, PenggunaLogin>(
        "SELECT p.id, p.username, p.nama, p.peran
         FROM sesi s
         JOIN pengguna p ON p.id = s.pengguna_id
         WHERE s.token_hash = $1 AND s.kedaluwarsa_pada > $2 AND p.aktif",
    )
    .bind(hash_token(token))
    .bind(sekarang)
    .fetch_optional(db)
    .await?;
    Ok(pengguna)
}

/// Logout: menghapus baris sesi milik token ini.
pub async fn logout(db: &PgPool, token: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sesi WHERE token_hash = $1")
        .bind(hash_token(token))
        .execute(db)
        .await?;
    Ok(())
}

/// Mengganti password sendiri. Semua sesi lain milik pengguna ini dihapus,
/// tetapi sesi yang sedang dipakai (`token_sekarang`) tetap berlaku.
pub async fn ganti_password(
    db: &PgPool,
    pengguna_id: i64,
    password_lama: &str,
    password_baru: &str,
    token_sekarang: &str,
) -> Result<(), AppError> {
    let hash_lama: String = sqlx::query_scalar("SELECT password_hash FROM pengguna WHERE id = $1")
        .bind(pengguna_id)
        .fetch_optional(db)
        .await?
        .ok_or(AppError::TidakDitemukan)?;

    if !verifikasi_password(password_lama.to_string(), hash_lama).await? {
        return Err(AppError::Validasi("Password lama salah".to_string()));
    }

    let hash_baru = hash_password(password_baru.to_string()).await?;

    let mut tx = db.begin().await?;
    sqlx::query("UPDATE pengguna SET password_hash = $1 WHERE id = $2")
        .bind(hash_baru)
        .bind(pengguna_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1 AND token_hash <> $2")
        .bind(pengguna_id)
        .bind(hash_token(token_sekarang))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Membuat akun pemilik pertama jika tabel `pengguna` masih kosong.
///
/// Mengembalikan `true` jika akun baru dibuat. Gagal jika tabel kosong tetapi
/// username atau password pemilik tidak diberikan.
pub async fn bootstrap_pemilik(
    db: &PgPool,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<bool, AppError> {
    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pengguna")
        .fetch_one(db)
        .await?;
    if jumlah > 0 {
        return Ok(false);
    }

    let (Some(username), Some(password)) = (username, password) else {
        return Err(AppError::Internal(
            "tabel pengguna masih kosong; isi PEMILIK_USERNAME dan PEMILIK_PASSWORD di .env \
             untuk membuat akun pemilik pertama"
                .to_string(),
        ));
    };
    let username = validasi::username(username)
        .map_err(|e| AppError::Internal(format!("PEMILIK_USERNAME tidak valid: {e}")))?;
    let password = validasi::password(password)
        .map_err(|e| AppError::Internal(format!("PEMILIK_PASSWORD tidak valid: {e}")))?;

    pengguna::buat(
        db,
        PenggunaBaru {
            username,
            nama: "Pemilik".to_string(),
            password,
            peran: Peran::Pemilik,
        },
    )
    .await?;
    Ok(true)
}

/// Menghapus sesi yang sudah kedaluwarsa. Mengembalikan jumlah baris terhapus.
pub async fn bersihkan_sesi_kedaluwarsa(
    db: &PgPool,
    sekarang: DateTime<Utc>,
) -> Result<u64, AppError> {
    let hasil = sqlx::query("DELETE FROM sesi WHERE kedaluwarsa_pada <= $1")
        .bind(sekarang)
        .execute(db)
        .await?;
    Ok(hasil.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_acak_64_karakter_hex() {
        let a = buat_token();
        let b = buat_token();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn hash_token_berbeda_dari_token() {
        let token = buat_token();
        let hash = hash_token(&token);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, token);
        assert_eq!(hash, hash_token(&token));
    }

    #[tokio::test]
    async fn hash_dan_verifikasi_password() {
        let hash = hash_password("rahasia-sekali".to_string()).await.unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(
            verifikasi_password("rahasia-sekali".to_string(), hash.clone())
                .await
                .unwrap()
        );
        assert!(
            !verifikasi_password("salah".to_string(), hash)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn hash_tiruan_adalah_hash_yang_sah() {
        // Jika HASH_TIRUAN rusak, verifikasi akan gagal parse (bukan sekadar
        // "password salah") dan waktunya tidak lagi menyerupai login sungguhan.
        assert!(
            !verifikasi_password("apa saja".to_string(), HASH_TIRUAN.to_string())
                .await
                .unwrap()
        );
        assert!(argon2::password_hash::phc::PasswordHash::new(HASH_TIRUAN).is_ok());
    }
}
