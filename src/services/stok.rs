//! Satu-satunya pintu untuk mengubah stok produk (aturan 8.1).
//!
//! Kolom `produk.stok` hanya boleh diubah lewat [`ubah_stok`]. Fungsi ini selalu
//! menulis satu baris `mutasi_stok` di transaksi database yang sama, sehingga
//! setiap perubahan stok bisa ditelusuri dan berlaku invarian:
//! `produk.stok` = jumlah seluruh `mutasi_stok.jumlah` milik produk itu.

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};

use crate::error::AppError;
use crate::models::produk::Produk;
use crate::models::stok::{JenisMutasi, MutasiStok};
use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};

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

// ---------------------------------------------------------------------------
// Barang masuk, penyesuaian, riwayat, dan stok menipis
// ---------------------------------------------------------------------------

/// Mencatat barang masuk. Jika `harga_beli_baru` diisi, harga beli produk ikut
/// diperbarui (misalnya karena harga dari supplier naik).
pub async fn barang_masuk(
    db: &PgPool,
    produk_id: i64,
    jumlah: i32,
    harga_beli_baru: Option<i64>,
    catatan: &str,
    pengguna_id: i64,
) -> Result<i32, AppError> {
    if jumlah <= 0 {
        return Err(AppError::Validasi(
            "Jumlah barang masuk harus lebih dari 0".to_string(),
        ));
    }

    let mut tx = db.begin().await?;
    if let Some(harga) = harga_beli_baru {
        // Ini hanya mengubah harga beli, bukan stok, jadi boleh di luar ubah_stok.
        sqlx::query("UPDATE produk SET harga_beli = $1, diperbarui_pada = now() WHERE id = $2")
            .bind(harga)
            .bind(produk_id)
            .execute(&mut *tx)
            .await?;
    }
    let stok_setelah = ubah_stok(
        &mut tx,
        produk_id,
        jumlah,
        JenisMutasi::Masuk,
        None,
        pengguna_id,
        catatan,
    )
    .await?;
    tx.commit().await?;
    Ok(stok_setelah)
}

/// Hasil stok opname.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HasilPenyesuaian {
    /// Stok fisik sama dengan stok sistem; tidak ada mutasi yang dicatat.
    TidakBerubah,
    /// Stok diubah sebesar selisih (positif atau negatif).
    Disesuaikan { selisih: i32, stok_setelah: i32 },
}

/// Stok opname: menyamakan stok sistem dengan hasil hitung fisik.
pub async fn sesuaikan_stok(
    db: &PgPool,
    produk_id: i64,
    stok_fisik: i32,
    alasan: &str,
    pengguna_id: i64,
) -> Result<HasilPenyesuaian, AppError> {
    if stok_fisik < 0 {
        return Err(AppError::Validasi(
            "Stok fisik tidak boleh negatif".to_string(),
        ));
    }
    if alasan.trim().is_empty() {
        return Err(AppError::Validasi(
            "Alasan penyesuaian wajib diisi".to_string(),
        ));
    }

    let mut tx = db.begin().await?;

    // `FOR UPDATE` mengunci baris produk sampai transaksi selesai. Tanpa kunci,
    // penjualan yang terjadi di antara SELECT dan UPDATE akan membuat selisih
    // yang kita hitung menjadi salah.
    let stok_sistem: i32 = sqlx::query_scalar("SELECT stok FROM produk WHERE id = $1 FOR UPDATE")
        .bind(produk_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::TidakDitemukan)?;

    let selisih = stok_fisik - stok_sistem;
    if selisih == 0 {
        // Tidak ada yang diubah; transaksi di-rollback otomatis saat `tx` di-drop.
        return Ok(HasilPenyesuaian::TidakBerubah);
    }

    let stok_setelah = ubah_stok(
        &mut tx,
        produk_id,
        selisih,
        JenisMutasi::Penyesuaian,
        None,
        pengguna_id,
        alasan.trim(),
    )
    .await?;
    tx.commit().await?;
    Ok(HasilPenyesuaian::Disesuaikan {
        selisih,
        stok_setelah,
    })
}

/// Kriteria riwayat mutasi. Batas waktu dalam UTC; `sampai` eksklusif.
#[derive(Debug, Clone, Default)]
pub struct FilterMutasi {
    pub produk_id: Option<i64>,
    pub jenis: Option<JenisMutasi>,
    pub dari: Option<DateTime<Utc>>,
    pub sampai: Option<DateTime<Utc>>,
}

/// Riwayat mutasi terbaru lebih dulu, 50 baris per halaman.
pub async fn riwayat_mutasi(
    db: &PgPool,
    filter: &FilterMutasi,
    hal: i64,
) -> Result<Halaman<MutasiStok>, AppError> {
    let baris = sqlx::query_as::<_, MutasiStok>(
        "SELECT m.id, m.produk_id, p.nama AS nama_produk, m.jenis, m.jumlah, m.stok_setelah,
                m.transaksi_id, u.nama AS nama_pengguna, m.catatan, m.dibuat_pada
         FROM mutasi_stok m
         JOIN produk p ON p.id = m.produk_id
         JOIN pengguna u ON u.id = m.pengguna_id
         WHERE ($1::bigint IS NULL OR m.produk_id = $1)
           AND ($2::text IS NULL OR m.jenis = $2)
           AND ($3::timestamptz IS NULL OR m.dibuat_pada >= $3)
           AND ($4::timestamptz IS NULL OR m.dibuat_pada < $4)
         ORDER BY m.dibuat_pada DESC, m.id DESC
         LIMIT $5 OFFSET $6",
    )
    .bind(filter.produk_id)
    .bind(filter.jenis.map(|j| j.as_str()))
    .bind(filter.dari)
    .bind(filter.sampai)
    .bind(BARIS_PER_HALAMAN + 1)
    .bind(offset_halaman(hal))
    .fetch_all(db)
    .await?;
    Ok(Halaman::dari_baris(baris, hal))
}

/// Produk aktif yang stoknya sama dengan atau di bawah stok minimum,
/// yang paling kekurangan lebih dulu.
pub async fn produk_menipis(db: &PgPool) -> Result<Vec<Produk>, AppError> {
    let daftar = sqlx::query_as::<_, Produk>(
        "SELECT p.*, k.nama AS nama_kategori
         FROM produk p
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE p.aktif AND p.stok <= p.stok_minimum
         ORDER BY (p.stok_minimum - p.stok) DESC, p.nama",
    )
    .fetch_all(db)
    .await?;
    Ok(daftar)
}
