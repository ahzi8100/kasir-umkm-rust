//! Tes Tahap 5 (service): keranjang dan pembayaran.

mod common;

use chrono_tz::Asia::Jakarta;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::transaksi::MetodeBayar;
use kasir_umkm::services::transaksi::{self, InputBayar};
use kasir_umkm::services::{keranjang, produk, stok};
use sqlx::PgPool;

async fn siapkan(db: &PgPool) -> (i64, i64, i64) {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let mi = buat_produk(db, "Mi instan goreng", 3_500, 10, pemilik).await;
    let air = buat_produk(db, "Air mineral 600 ml", 4_000, 5, pemilik).await;
    isi_keranjang(db, kasir, mi, 2).await;
    isi_keranjang(db, kasir, air, 1).await;
    (kasir, mi, air)
}

// ---------------------------------------------------------------------------
// Keranjang
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn menambah_produk_yang_sama_menjumlahkan(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    isi_keranjang(&db, kasir, mi, 3).await;
    let isi = keranjang::isi(&db, kasir).await.unwrap();
    let baris = isi.baris.iter().find(|b| b.item.produk_id == mi).unwrap();
    assert_eq!(baris.item.jumlah, 5);
    assert_eq!(baris.subtotal, 17_500);
    assert_eq!(isi.subtotal, 21_500);
    assert_eq!(isi.jumlah_barang(), 6);
}

#[sqlx::test]
async fn jumlah_melebihi_stok_ditolak(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    let hasil = keranjang::tambah(&db, kasir, mi, 9).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.starts_with("Stok tersisa 10")));
    let hasil = keranjang::ubah_jumlah(&db, kasir, air, 6).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.starts_with("Stok tersisa 5")));

    // Jumlah di keranjang tidak berubah setelah penolakan.
    let isi = keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.jumlah_barang(), 3);
}

#[sqlx::test]
async fn ubah_jumlah_nol_menghapus_dan_mengurangi_selalu_boleh(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    keranjang::ubah_jumlah(&db, kasir, air, 0).await.unwrap();

    // Stok turun di bawah jumlah keranjang; mengurangi tetap boleh, menambah tidak.
    let pemilik: i64 = sqlx::query_scalar("SELECT id FROM pengguna WHERE username = 'pemilik'")
        .fetch_one(&db)
        .await
        .unwrap();
    isi_keranjang(&db, kasir, mi, 6).await; // keranjang: 8
    stok::sesuaikan_stok(&db, mi, 5, "Rusak", pemilik)
        .await
        .unwrap();
    keranjang::ubah_jumlah(&db, kasir, mi, 7).await.unwrap();
    assert!(keranjang::ubah_jumlah(&db, kasir, mi, 8).await.is_err());

    let isi = keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.baris.len(), 1);
    assert_eq!(isi.baris[0].item.jumlah, 7);

    keranjang::kosongkan(&db, kasir).await.unwrap();
    assert!(keranjang::isi(&db, kasir).await.unwrap().kosong());
}

#[sqlx::test]
async fn produk_nonaktif_tidak_bisa_ditambahkan(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    produk::atur_aktif(&db, mi, false).await.unwrap();
    let hasil = keranjang::tambah(&db, kasir, mi, 1).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
}

#[sqlx::test]
async fn keranjang_terpisah_per_kasir_dan_harga_selalu_terkini(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let kasir2 = buat_pengguna(&db, "kasir2", Peran::Kasir).await;
    assert!(keranjang::isi(&db, kasir2).await.unwrap().kosong());

    sqlx::query("UPDATE produk SET harga_jual = 4000 WHERE id = $1")
        .bind(mi)
        .execute(&db)
        .await
        .unwrap();
    let isi = keranjang::isi(&db, kasir).await.unwrap();
    assert_eq!(isi.subtotal, 2 * 4_000 + 4_000);
}

// ---------------------------------------------------------------------------
// Pembayaran
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn checkout_berhasil(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    let id = transaksi::bayar(&db, kasir, &bayar_tunai(20_000), waktu_tes(), Jakarta)
        .await
        .unwrap();

    // Stok berkurang dan invarian tetap terjaga.
    assert_eq!(stok_produk(&db, mi).await, 8);
    assert_eq!(stok_produk(&db, air).await, 4);
    assert_eq!(total_mutasi(&db, mi).await, 8);

    // Mutasi penjualan tercatat dengan id transaksi.
    let mutasi: Vec<(i64, i32, Option<i64>)> = sqlx::query_as(
        "SELECT produk_id, jumlah, transaksi_id FROM mutasi_stok WHERE jenis = 'penjualan' ORDER BY produk_id",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(mutasi, vec![(mi, -2, Some(id)), (air, -1, Some(id))]);

    // Keranjang kosong.
    assert!(keranjang::isi(&db, kasir).await.unwrap().kosong());

    // Angka transaksi dan nomor dengan tanggal WIB (00.30 WIB tanggal 4).
    let pemilik = kasir_umkm::models::pengguna::PenggunaLogin {
        id: 0,
        username: "x".to_string(),
        nama: "x".to_string(),
        peran: Peran::Pemilik,
    };
    let t = transaksi::ambil(&db, id, &pemilik).await.unwrap();
    assert_eq!(t.nomor, format!("TRX-20261204-{id:06}"));
    assert_eq!((t.subtotal, t.diskon, t.total), (11_000, 0, 11_000));
    assert_eq!((t.dibayar, t.kembalian), (20_000, 9_000));
    assert_eq!(t.nama_kasir, "Nama kasir1");
    assert_eq!(t.dibuat_pada, waktu_tes());

    let item = transaksi::item(&db, id).await.unwrap();
    assert_eq!(item.len(), 2);
    assert_eq!(item[0].nama_produk, "Mi instan goreng");
    assert_eq!(
        (item[0].harga_satuan, item[0].harga_beli_satuan),
        (3_500, 2_800)
    );
    assert_eq!((item[0].jumlah, item[0].subtotal), (2, 7_000));
}

#[sqlx::test]
async fn harga_dikunci_saat_transaksi(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let id = transaksi::bayar(&db, kasir, &bayar_tunai(11_000), waktu_tes(), Jakarta)
        .await
        .unwrap();
    sqlx::query("UPDATE produk SET harga_jual = 9999, nama = 'Nama baru' WHERE id = $1")
        .bind(mi)
        .execute(&db)
        .await
        .unwrap();
    let item = transaksi::item(&db, id).await.unwrap();
    assert_eq!(item[0].nama_produk, "Mi instan goreng");
    assert_eq!(item[0].harga_satuan, 3_500);
}

#[sqlx::test]
async fn stok_kurang_membatalkan_seluruh_transaksi(db: PgPool) {
    let (kasir, mi, air) = siapkan(&db).await;
    // Stok air berkurang setelah masuk keranjang (misalnya dijual kasir lain).
    sqlx::query("UPDATE produk SET stok = 0 WHERE id = $1")
        .bind(air)
        .execute(&db)
        .await
        .unwrap();

    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(20_000), waktu_tes(), Jakarta).await;
    assert!(
        matches!(&hasil, Err(AppError::Konflik(p)) if p.contains("Air mineral 600 ml")),
        "{hasil:?}"
    );

    // Tidak ada transaksi, item, atau mutasi penjualan; stok mi tetap utuh.
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
    assert_eq!(
        hitung_baris(&db, "SELECT COUNT(*) FROM transaksi_item").await,
        0
    );
    assert_eq!(
        hitung_baris(
            &db,
            "SELECT COUNT(*) FROM mutasi_stok WHERE jenis = 'penjualan'"
        )
        .await,
        0
    );
    assert_eq!(stok_produk(&db, mi).await, 10);
    // Keranjang tetap ada agar kasir bisa memperbaikinya.
    assert_eq!(keranjang::isi(&db, kasir).await.unwrap().baris.len(), 2);
}

#[sqlx::test]
async fn diskon_melebihi_subtotal_ditolak(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let input = InputBayar {
        diskon: 11_001,
        metode_bayar: MetodeBayar::Qris,
        dibayar: None,
    };
    let hasil = transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.contains("Diskon")));
    assert_eq!(stok_produk(&db, mi).await, 10);
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
}

#[sqlx::test]
async fn pembayaran_tunai_kurang_ditolak(db: PgPool) {
    let (kasir, _, _) = siapkan(&db).await;
    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(10_999), waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p == "Uang dibayar kurang Rp1"));
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
}

#[sqlx::test]
async fn non_tunai_kembalian_nol(db: PgPool) {
    let (kasir, _, _) = siapkan(&db).await;
    let input = InputBayar {
        diskon: 1_000,
        metode_bayar: MetodeBayar::Transfer,
        dibayar: Some(50_000),
    };
    let id = transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta)
        .await
        .unwrap();
    let (total, dibayar, kembalian, metode): (i64, i64, i64, String) = sqlx::query_as(
        "SELECT total, dibayar, kembalian, metode_bayar FROM transaksi WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((total, dibayar, kembalian), (10_000, 10_000, 0));
    assert_eq!(metode, "transfer");
}

#[sqlx::test]
async fn produk_nonaktif_di_keranjang_ditolak(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    produk::atur_aktif(&db, mi, false).await.unwrap();
    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(20_000), waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p.contains("Mi instan goreng")));
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 0);
}

#[sqlx::test]
async fn keranjang_kosong_ditolak(db: PgPool) {
    let kasir = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let hasil = transaksi::bayar(&db, kasir, &bayar_tunai(1_000), waktu_tes(), Jakarta).await;
    assert!(matches!(hasil, Err(AppError::Validasi(p)) if p == "Keranjang masih kosong"));
}

#[sqlx::test]
async fn dua_kasir_berebut_stok_terakhir(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kasir1 = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let kasir2 = buat_pengguna(&db, "kasir2", Peran::Kasir).await;
    let roti = buat_produk(&db, "Roti tawar", 16_000, 1, pemilik).await;
    isi_keranjang(&db, kasir1, roti, 1).await;
    isi_keranjang(&db, kasir2, roti, 1).await;

    // Kedua pembayaran berjalan bersamaan; hanya satu yang boleh berhasil.
    let input = bayar_tunai(20_000);
    let (a, b) = tokio::join!(
        transaksi::bayar(&db, kasir1, &input, waktu_tes(), Jakarta),
        transaksi::bayar(&db, kasir2, &input, waktu_tes(), Jakarta),
    );
    let berhasil = [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count();
    assert_eq!(berhasil, 1, "a={a:?} b={b:?}");
    assert_eq!(stok_produk(&db, roti).await, 0);
    assert_eq!(total_mutasi(&db, roti).await, 0);
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 1);
}

#[sqlx::test]
async fn klik_ganda_bayar_hanya_membuat_satu_transaksi(db: PgPool) {
    let (kasir, mi, _) = siapkan(&db).await;
    let input = bayar_tunai(20_000);
    let (a, b) = tokio::join!(
        transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta),
        transaksi::bayar(&db, kasir, &input, waktu_tes(), Jakarta),
    );
    assert!(a.is_ok() != b.is_ok(), "a={a:?} b={b:?}");
    let gagal = if a.is_err() { a } else { b };
    assert!(matches!(gagal, Err(AppError::Validasi(p)) if p == "Keranjang masih kosong"));
    assert_eq!(hitung_baris(&db, "SELECT COUNT(*) FROM transaksi").await, 1);
    assert_eq!(stok_produk(&db, mi).await, 8);
}
