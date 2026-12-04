//! Satu-satunya pintu untuk mengubah stok produk (aturan 8.1).
//!
//! Kolom `produk.stok` hanya boleh diubah lewat [`ubah_stok`]. Fungsi ini selalu
//! menulis satu baris `mutasi_stok` di transaksi database yang sama, sehingga
//! setiap perubahan stok bisa ditelusuri dan berlaku invarian:
//! `produk.stok` = jumlah seluruh `mutasi_stok.jumlah` milik produk itu.

use sqlx::{Postgres, Transaction};

use crate::error::AppError;
use crate::models::stok::JenisMutasi;

/// Menambah (`jumlah` positif) atau mengurangi (`jumlah` negatif) stok produk,
/// lalu mencatat mutasinya. Mengembalikan stok setelah perubahan.
///
/// Parameter `tx` bertipe `&mut Transaction`, bukan pool. Dengan begitu
/// compiler memaksa pemanggil menjalankannya di dalam transaksi database:
/// jika langkah lain dalam transaksi itu gagal, perubahan stok ikut dibatalkan.
/// `'_` adalah *lifetime*: transaksi ini meminjam koneksi dari pool, dan
/// pinjaman itu harus tetap hidup selama `tx` dipakai.
pub async fn ubah_stok(
    tx: &mut Transaction<'_, Postgres>,
    produk_id: i64,
    jumlah: i32,
    jenis: JenisMutasi,
    transaksi_id: Option<i64>,
    pengguna_id: i64,
    catatan: &str,
) -> Result<i32, AppError> {
    if jumlah == 0 {
        return Err(AppError::Validasi(
            "Jumlah perubahan stok tidak boleh 0".to_string(),
        ));
    }

    // Update bersyarat: baris hanya berubah jika stok tidak menjadi negatif.
    // Pemeriksaan dan perubahan terjadi dalam satu perintah SQL, jadi aman
    // walaupun dua kasir menjual produk yang sama pada saat bersamaan.
    //
    // `&mut **tx`: `tx` adalah `&mut Transaction`; `*tx` adalah `Transaction`;
    // `**tx` adalah koneksi di dalamnya (lewat `Deref`). sqlx butuh `&mut` koneksi.
    let stok_setelah: Option<i32> = sqlx::query_scalar(
        "UPDATE produk
         SET stok = stok + $1, diperbarui_pada = now()
         WHERE id = $2 AND stok + $1 >= 0
         RETURNING stok",
    )
    .bind(jumlah)
    .bind(produk_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(stok_setelah) = stok_setelah else {
        // Tidak ada baris yang berubah: produknya tidak ada, atau stoknya kurang.
        let nama: Option<String> = sqlx::query_scalar("SELECT nama FROM produk WHERE id = $1")
            .bind(produk_id)
            .fetch_optional(&mut **tx)
            .await?;
        return match nama {
            Some(nama) => Err(AppError::Konflik(format!("Stok {nama} tidak cukup"))),
            None => Err(AppError::TidakDitemukan),
        };
    };

    sqlx::query(
        "INSERT INTO mutasi_stok (produk_id, jenis, jumlah, stok_setelah, transaksi_id, pengguna_id, catatan)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(produk_id)
    .bind(jenis.as_str())
    .bind(jumlah)
    .bind(stok_setelah)
    .bind(transaksi_id)
    .bind(pengguna_id)
    .bind(catatan)
    .execute(&mut **tx)
    .await?;

    Ok(stok_setelah)
}
