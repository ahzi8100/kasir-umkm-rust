//! Kelola akun pengguna oleh pemilik: daftar, tambah, aktif/nonaktif, reset password.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::{Pengguna, Peran};
use crate::services::{adalah_pelanggaran_unik, auth};

/// Data akun baru yang sudah divalidasi.
pub struct PenggunaBaru {
    pub username: String,
    pub nama: String,
    pub password: String,
    pub peran: Peran,
}

/// Semua akun, pemilik dulu lalu kasir, masing-masing urut username.
pub async fn daftar(db: &PgPool) -> Result<Vec<Pengguna>, AppError> {
    let daftar = sqlx::query_as::<_, Pengguna>(
        "SELECT id, username, nama, peran, aktif, dibuat_pada
         FROM pengguna ORDER BY peran DESC, username",
    )
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

pub async fn ambil(db: &PgPool, id: i64) -> Result<Pengguna, AppError> {
    sqlx::query_as::<_, Pengguna>(
        "SELECT id, username, nama, peran, aktif, dibuat_pada FROM pengguna WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::TidakDitemukan)
}

/// Membuat akun baru. Username yang sudah dipakai menghasilkan `Konflik`.
pub async fn buat(db: &PgPool, data: PenggunaBaru) -> Result<i64, AppError> {
    let hash = auth::hash_password(data.password).await?;
    let hasil = sqlx::query_scalar::<_, i64>(
        "INSERT INTO pengguna (username, nama, password_hash, peran)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(&data.username)
    .bind(&data.nama)
    .bind(hash)
    .bind(data.peran.as_str())
    .fetch_one(db)
    .await;

    match hasil {
        Ok(id) => Ok(id),
        Err(e) if adalah_pelanggaran_unik(&e) => {
            Err(AppError::Konflik("Username sudah dipakai".to_string()))
        }
        Err(e) => Err(e.into()),
    }
}

/// Mengaktifkan atau menonaktifkan akun.
///
/// Aturan: pemilik tidak bisa menonaktifkan dirinya sendiri, harus selalu ada
/// minimal satu pemilik aktif, dan akun yang dinonaktifkan langsung kehilangan
/// semua sesinya.
pub async fn atur_aktif(
    db: &PgPool,
    pelaku_id: i64,
    target_id: i64,
    aktif: bool,
) -> Result<Pengguna, AppError> {
    if pelaku_id == target_id && !aktif {
        return Err(AppError::Konflik(
            "Anda tidak bisa menonaktifkan akun sendiri".to_string(),
        ));
    }

    let mut tx = db.begin().await?;

    let target = sqlx::query_as::<_, Pengguna>(
        "SELECT id, username, nama, peran, aktif, dibuat_pada
         FROM pengguna WHERE id = $1 FOR UPDATE",
    )
    .bind(target_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::TidakDitemukan)?;

    if !aktif && target.aktif && target.peran == Peran::Pemilik {
        // Kunci semua baris pemilik aktif, supaya dua permintaan bersamaan
        // tidak sama-sama lolos lalu menyisakan nol pemilik aktif.
        let pemilik_aktif: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM pengguna WHERE peran = 'pemilik' AND aktif FOR UPDATE",
        )
        .fetch_all(&mut *tx)
        .await?;
        if pemilik_aktif.len() <= 1 {
            return Err(AppError::Konflik(
                "Harus selalu ada minimal satu pemilik aktif".to_string(),
            ));
        }
    }

    let diperbarui = sqlx::query_as::<_, Pengguna>(
        "UPDATE pengguna SET aktif = $1 WHERE id = $2
         RETURNING id, username, nama, peran, aktif, dibuat_pada",
    )
    .bind(aktif)
    .bind(target_id)
    .fetch_one(&mut *tx)
    .await?;

    if !aktif {
        sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(diperbarui)
}

/// Pemilik mengatur password baru untuk akun lain. Semua sesi akun itu dihapus.
pub async fn reset_password(
    db: &PgPool,
    target_id: i64,
    password_baru: &str,
) -> Result<(), AppError> {
    let hash = auth::hash_password(password_baru.to_string()).await?;

    let mut tx = db.begin().await?;
    let hasil = sqlx::query("UPDATE pengguna SET password_hash = $1 WHERE id = $2")
        .bind(hash)
        .bind(target_id)
        .execute(&mut *tx)
        .await?;
    if hasil.rows_affected() == 0 {
        return Err(AppError::TidakDitemukan);
    }
    sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1")
        .bind(target_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
