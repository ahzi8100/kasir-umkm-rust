//! Keranjang belanja per kasir (tabel `keranjang_item`).
//!
//! Keranjang disimpan di database, bukan di cookie atau browser, sehingga tetap
//! utuh walaupun halaman di-refresh atau kasir logout. Harga selalu dibaca dari
//! produk saat ini; harga baru "dikunci" ketika transaksi dibuat.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::keranjang::{BarisKeranjang, ItemKeranjang, Keranjang};

fn total_terlalu_besar() -> AppError {
    AppError::Validasi("Total belanja terlalu besar".to_string())
}

/// Isi keranjang kasir beserta subtotal per item dan subtotal keseluruhan.
pub async fn isi(db: &PgPool, pengguna_id: i64) -> Result<Keranjang, AppError> {
    let daftar = sqlx::query_as::<_, ItemKeranjang>(
        "SELECT k.produk_id, p.nama, p.satuan, p.harga_jual, p.stok, p.aktif, k.jumlah
         FROM keranjang_item k
         JOIN produk p ON p.id = k.produk_id
         WHERE k.pengguna_id = $1
         ORDER BY k.ditambahkan_pada, k.produk_id",
    )
    .bind(pengguna_id)
    .fetch_all(db)
    .await?;

    let mut keranjang = Keranjang::default();
    for item in daftar {
        // checked_mul dan checked_add: overflow menjadi error, bukan angka salah.
        let subtotal = item
            .harga_jual
            .checked_mul(i64::from(item.jumlah))
            .ok_or_else(total_terlalu_besar)?;
        keranjang.subtotal = keranjang
            .subtotal
            .checked_add(subtotal)
            .ok_or_else(total_terlalu_besar)?;
        keranjang.baris.push(BarisKeranjang { item, subtotal });
    }
    Ok(keranjang)
}

/// Menambah produk ke keranjang. Jika produk sudah ada, jumlahnya ditambahkan.
///
/// Jumlah total di keranjang tidak boleh melebihi stok saat ini. Ini hanya
/// pemeriksaan awal agar kasir cepat tahu; pemeriksaan final ada di `bayar`.
pub async fn tambah(
    db: &PgPool,
    pengguna_id: i64,
    produk_id: i64,
    jumlah: i32,
) -> Result<(), AppError> {
    if jumlah <= 0 {
        return Err(AppError::Validasi("Jumlah harus lebih dari 0".to_string()));
    }

    let (nama, stok, aktif): (String, i32, bool) =
        sqlx::query_as("SELECT nama, stok, aktif FROM produk WHERE id = $1")
            .bind(produk_id)
            .fetch_optional(db)
            .await?
            .ok_or(AppError::TidakDitemukan)?;
    if !aktif {
        return Err(AppError::Validasi(format!(
            "{nama} sudah tidak dijual (nonaktif)"
        )));
    }

    let sudah_ada: i32 = sqlx::query_scalar(
        "SELECT jumlah FROM keranjang_item WHERE pengguna_id = $1 AND produk_id = $2",
    )
    .bind(pengguna_id)
    .bind(produk_id)
    .fetch_optional(db)
    .await?
    .unwrap_or(0);
    let jumlah_baru = sudah_ada
        .checked_add(jumlah)
        .ok_or_else(|| AppError::Validasi("Jumlah terlalu besar".to_string()))?;
    if jumlah_baru > stok {
        return Err(AppError::Validasi(format!("Stok tersisa {stok} ({nama})")));
    }

    sqlx::query(
        "INSERT INTO keranjang_item (pengguna_id, produk_id, jumlah)
         VALUES ($1, $2, $3)
         ON CONFLICT (pengguna_id, produk_id)
         DO UPDATE SET jumlah = keranjang_item.jumlah + EXCLUDED.jumlah",
    )
    .bind(pengguna_id)
    .bind(produk_id)
    .bind(jumlah)
    .execute(db)
    .await?;
    Ok(())
}

/// Mengganti jumlah item di keranjang; 0 berarti menghapus item.
///
/// Mengurangi jumlah selalu boleh, walaupun stok sudah turun di bawah jumlah
/// di keranjang, agar kasir bisa menyesuaikan keranjangnya. Menambah jumlah
/// diperiksa terhadap stok dan status aktif produk.
pub async fn ubah_jumlah(
    db: &PgPool,
    pengguna_id: i64,
    produk_id: i64,
    jumlah: i32,
) -> Result<(), AppError> {
    if jumlah < 0 {
        return Err(AppError::Validasi("Jumlah tidak boleh negatif".to_string()));
    }
    if jumlah == 0 {
        sqlx::query("DELETE FROM keranjang_item WHERE pengguna_id = $1 AND produk_id = $2")
            .bind(pengguna_id)
            .bind(produk_id)
            .execute(db)
            .await?;
        return Ok(());
    }

    let (jumlah_lama, nama, stok, aktif): (i32, String, i32, bool) = sqlx::query_as(
        "SELECT k.jumlah, p.nama, p.stok, p.aktif
         FROM keranjang_item k
         JOIN produk p ON p.id = k.produk_id
         WHERE k.pengguna_id = $1 AND k.produk_id = $2",
    )
    .bind(pengguna_id)
    .bind(produk_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::Validasi("Produk ini tidak ada di keranjang".to_string()))?;

    if jumlah > jumlah_lama {
        if !aktif {
            return Err(AppError::Validasi(format!(
                "{nama} sudah tidak dijual (nonaktif)"
            )));
        }
        if jumlah > stok {
            return Err(AppError::Validasi(format!("Stok tersisa {stok} ({nama})")));
        }
    }

    sqlx::query("UPDATE keranjang_item SET jumlah = $3 WHERE pengguna_id = $1 AND produk_id = $2")
        .bind(pengguna_id)
        .bind(produk_id)
        .bind(jumlah)
        .execute(db)
        .await?;
    Ok(())
}

/// Menghapus seluruh isi keranjang kasir.
pub async fn kosongkan(db: &PgPool, pengguna_id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM keranjang_item WHERE pengguna_id = $1")
        .bind(pengguna_id)
        .execute(db)
        .await?;
    Ok(())
}
