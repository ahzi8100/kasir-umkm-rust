//! Laporan penjualan: ringkasan, per hari, produk terlaris, per kategori,
//! per metode bayar, dan ekspor CSV.
//!
//! Semua angka hanya menghitung transaksi berstatus `selesai`. Periode diisi
//! dalam tanggal lokal toko, lalu dikonversi menjadi batas UTC sebelum
//! dikirim ke SQL. Pengelompokan per hari memakai
//! `(dibuat_pada AT TIME ZONE <zona toko>)::date`.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::laporan::{
    PenjualanHarian, PenjualanKategori, PenjualanMetode, Periode, ProdukTerlaris, RincianKategori,
    RingkasanPenjualan,
};
use crate::models::transaksi::{MetodeBayar, TransaksiItem};
use crate::util::waktu;

fn angka_terlalu_besar() -> AppError {
    AppError::Internal("angka laporan melampaui batas i64".to_string())
}

/// Menghitung rata-rata dan laba kotor dari jumlah mentah.
///
/// Rata-rata dibulatkan ke bawah (pembagian bilangan bulat), dan 0 jika belum
/// ada transaksi, agar tidak terjadi pembagian dengan nol.
pub fn hitung_ringkasan(
    omzet: i64,
    jumlah_transaksi: i64,
    modal: i64,
) -> Option<RingkasanPenjualan> {
    let rata_rata = if jumlah_transaksi == 0 {
        0
    } else {
        omzet.checked_div(jumlah_transaksi)?
    };
    Some(RingkasanPenjualan {
        omzet,
        jumlah_transaksi,
        rata_rata,
        laba_kotor: omzet.checked_sub(modal)?,
    })
}

/// Laba kotor satu transaksi: total − Σ (harga beli satuan × jumlah).
pub fn laba_kotor(total: i64, item: &[TransaksiItem]) -> Option<i64> {
    let mut modal: i64 = 0;
    for i in item {
        let nilai = i.harga_beli_satuan.checked_mul(i64::from(i.jumlah))?;
        modal = modal.checked_add(nilai)?;
    }
    total.checked_sub(modal)
}

/// Omzet, jumlah transaksi, rata-rata, dan laba kotor dalam periode.
pub async fn ringkasan(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<RingkasanPenjualan, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let (jumlah, omzet, modal): (i64, i64, i64) = sqlx::query_as(
        "WITH t AS (
             SELECT id, total FROM transaksi
             WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
         )
         SELECT
             (SELECT COUNT(*) FROM t),
             (SELECT COALESCE(SUM(total), 0)::BIGINT FROM t),
             (SELECT COALESCE(SUM(i.harga_beli_satuan * i.jumlah), 0)::BIGINT
              FROM transaksi_item i JOIN t ON t.id = i.transaksi_id)",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_one(db)
    .await?;
    hitung_ringkasan(omzet, jumlah, modal).ok_or_else(angka_terlalu_besar)
}

/// Penjualan per hari, termasuk hari tanpa transaksi (bernilai 0).
pub async fn per_hari(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<Vec<PenjualanHarian>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let baris: Vec<(NaiveDate, i64, i64, i64)> = sqlx::query_as(
        "WITH t AS (
             SELECT id, total, (dibuat_pada AT TIME ZONE $3)::date AS tanggal
             FROM transaksi
             WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
         ),
         modal AS (
             SELECT i.transaksi_id, SUM(i.harga_beli_satuan * i.jumlah) AS modal
             FROM transaksi_item i JOIN t ON t.id = i.transaksi_id
             GROUP BY i.transaksi_id
         )
         SELECT t.tanggal, COUNT(*), SUM(t.total)::BIGINT, COALESCE(SUM(modal.modal), 0)::BIGINT
         FROM t LEFT JOIN modal ON modal.transaksi_id = t.id
         GROUP BY t.tanggal",
    )
    .bind(awal)
    .bind(akhir)
    .bind(zona.name())
    .fetch_all(db)
    .await?;

    // SQL hanya mengembalikan hari yang ada transaksinya. BTreeMap menyimpan
    // hasilnya menurut tanggal, lalu setiap tanggal periode dicari di sana.
    let menurut_tanggal: BTreeMap<NaiveDate, (i64, i64, i64)> = baris
        .into_iter()
        .map(|(tanggal, jumlah, omzet, modal)| (tanggal, (jumlah, omzet, modal)))
        .collect();

    periode
        .semua_tanggal()
        .map(|tanggal| {
            let (jumlah, omzet, modal) = menurut_tanggal.get(&tanggal).copied().unwrap_or_default();
            Ok(PenjualanHarian {
                tanggal,
                omzet,
                jumlah_transaksi: jumlah,
                laba_kotor: omzet.checked_sub(modal).ok_or_else(angka_terlalu_besar)?,
            })
        })
        .collect()
}

/// Produk terlaris menurut jumlah terjual, beserta nilai penjualannya.
pub async fn produk_terlaris(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
    batas: i64,
) -> Result<Vec<ProdukTerlaris>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let daftar = sqlx::query_as::<_, ProdukTerlaris>(
        "SELECT i.produk_id, p.nama, SUM(i.jumlah)::BIGINT AS jumlah, SUM(i.subtotal)::BIGINT AS nilai
         FROM transaksi_item i
         JOIN transaksi t ON t.id = i.transaksi_id
         JOIN produk p ON p.id = i.produk_id
         WHERE t.status = 'selesai' AND t.dibuat_pada >= $1 AND t.dibuat_pada < $2
         GROUP BY i.produk_id, p.nama
         ORDER BY jumlah DESC, nilai DESC, p.nama
         LIMIT $3",
    )
    .bind(awal)
    .bind(akhir)
    .bind(batas)
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Nilai penjualan per kategori (subtotal item sebelum diskon, kategori saat ini),
/// ditambah total diskon sebagai baris terpisah.
pub async fn per_kategori(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<RincianKategori, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let baris = sqlx::query_as::<_, PenjualanKategori>(
        "SELECT COALESCE(k.nama, 'Tanpa kategori') AS nama_kategori, SUM(i.subtotal)::BIGINT AS nilai
         FROM transaksi_item i
         JOIN transaksi t ON t.id = i.transaksi_id
         JOIN produk p ON p.id = i.produk_id
         LEFT JOIN kategori k ON k.id = p.kategori_id
         WHERE t.status = 'selesai' AND t.dibuat_pada >= $1 AND t.dibuat_pada < $2
         GROUP BY k.id, k.nama
         ORDER BY nilai DESC, nama_kategori",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_all(db)
    .await?;

    let diskon: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(diskon), 0)::BIGINT FROM transaksi
         WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_one(db)
    .await?;

    // Agregasi di Rust dengan iterator: try_fold berhenti di overflow pertama.
    let total = baris
        .iter()
        .try_fold(0_i64, |jumlah, b| jumlah.checked_add(b.nilai))
        .and_then(|jumlah| jumlah.checked_sub(diskon))
        .ok_or_else(angka_terlalu_besar)?;

    Ok(RincianKategori {
        baris,
        diskon,
        total,
    })
}

/// Penjualan per metode bayar, memakai `transaksi.total`.
pub async fn per_metode(
    db: &PgPool,
    periode: &Periode,
    zona: Tz,
) -> Result<Vec<PenjualanMetode>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let daftar = sqlx::query_as::<_, PenjualanMetode>(
        "SELECT metode_bayar, COUNT(*) AS jumlah_transaksi, SUM(total)::BIGINT AS nilai
         FROM transaksi
         WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
         GROUP BY metode_bayar
         ORDER BY nilai DESC, metode_bayar",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Satu baris ekspor CSV (satu transaksi).
#[derive(Debug, sqlx::FromRow)]
struct BarisCsv {
    dibuat_pada: DateTime<Utc>,
    nomor: String,
    nama_kasir: String,
    #[sqlx(try_from = "String")]
    metode_bayar: MetodeBayar,
    subtotal: i64,
    diskon: i64,
    total: i64,
    modal: i64,
}

/// Isi file CSV penjualan: satu baris per transaksi selesai.
///
/// Pemisahnya `;` karena Excel berbahasa Indonesia memakai koma sebagai pemisah
/// desimal. File diawali BOM UTF-8 agar Excel membaca huruf non-ASCII dengan benar.
pub async fn csv_penjualan(db: &PgPool, periode: &Periode, zona: Tz) -> Result<Vec<u8>, AppError> {
    let (awal, akhir) = periode.batas_utc(zona);
    let baris = sqlx::query_as::<_, BarisCsv>(
        "SELECT t.dibuat_pada, t.nomor, k.nama AS nama_kasir, t.metode_bayar,
                t.subtotal, t.diskon, t.total,
                COALESCE((SELECT SUM(i.harga_beli_satuan * i.jumlah)
                          FROM transaksi_item i WHERE i.transaksi_id = t.id), 0)::BIGINT AS modal
         FROM transaksi t
         JOIN pengguna k ON k.id = t.kasir_id
         WHERE t.status = 'selesai' AND t.dibuat_pada >= $1 AND t.dibuat_pada < $2
         ORDER BY t.dibuat_pada, t.id",
    )
    .bind(awal)
    .bind(akhir)
    .fetch_all(db)
    .await?;

    const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
    let mut penulis = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(BOM.to_vec());
    let gagal_tulis = |e: csv::Error| AppError::Internal(format!("gagal menulis CSV: {e}"));

    penulis
        .write_record([
            "Tanggal",
            "Nomor",
            "Kasir",
            "Metode",
            "Subtotal",
            "Diskon",
            "Total",
            "Laba kotor",
        ])
        .map_err(gagal_tulis)?;
    for b in baris {
        let laba = b
            .total
            .checked_sub(b.modal)
            .ok_or_else(angka_terlalu_besar)?;
        let tanggal = waktu::format_tanggal(&waktu::ke_zona_toko(b.dibuat_pada, zona));
        penulis
            .write_record([
                tanggal,
                b.nomor,
                b.nama_kasir,
                b.metode_bayar.to_string(),
                b.subtotal.to_string(),
                b.diskon.to_string(),
                b.total.to_string(),
                laba.to_string(),
            ])
            .map_err(gagal_tulis)?;
    }
    penulis
        .into_inner()
        .map_err(|e| AppError::Internal(format!("gagal menyelesaikan CSV: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rata_rata_dibulatkan_ke_bawah_dan_nol_tanpa_transaksi() {
        let r = hitung_ringkasan(49_000, 3, 40_000).unwrap();
        assert_eq!(r.rata_rata, 16_333);
        assert_eq!(r.laba_kotor, 9_000);
        let kosong = hitung_ringkasan(0, 0, 0).unwrap();
        assert_eq!(kosong, RingkasanPenjualan::default());
    }

    #[test]
    fn laba_kotor_per_transaksi() {
        let item = |harga_beli_satuan, jumlah| TransaksiItem {
            id: 0,
            transaksi_id: 0,
            produk_id: 0,
            nama_produk: String::new(),
            harga_satuan: 1,
            harga_beli_satuan,
            jumlah,
            subtotal: 0,
        };
        assert_eq!(
            laba_kotor(15_000, &[item(8_000, 1), item(4_000, 1)]),
            Some(3_000)
        );
        assert_eq!(laba_kotor(i64::MIN, &[item(1, 1)]), None);
    }
}
