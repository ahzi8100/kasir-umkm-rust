//! Tes Tahap 6: angka laporan, dasbor, dan ekspor CSV.
//!
//! Data terkendali (harga beli = 80% harga jual):
//! - T1 kasir1, 3 Des 10.00 WIB: Teh botol × 2 = 20.000, tunai. Modal 16.000.
//! - T2 kasir2, 4 Des 00.30 WIB (3 Des 17.30 UTC): Roti × 3 = 15.000, diskon 1.000,
//!   total 14.000, QRIS. Modal 12.000.
//! - T3 kasir1, 4 Des 09.00 WIB: Teh botol × 1 + Roti × 1 = 15.000, tunai. Modal 12.000.
//! - T4 kasir1, 4 Des 12.00 WIB: Teh botol × 5 = 50.000, lalu DIBATALKAN.
//!
//! Omzet 49.000, 3 transaksi, rata-rata 16.333, laba kotor 9.000.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use chrono_tz::Asia::Jakarta;
use common::*;
use kasir_umkm::models::laporan::{Periode, RingkasanPenjualan};
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::transaksi::MetodeBayar;
use kasir_umkm::services::transaksi::InputBayar;
use kasir_umkm::services::{laporan, produk, transaksi};
use kasir_umkm::util::waktu;
use sqlx::PgPool;

struct Data {
    teh: i64,
    t2: i64,
}

async fn siapkan(db: &PgPool) -> Data {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir1 = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let kasir2 = buat_pengguna(db, "kasir2", Peran::Kasir).await;

    let minuman = produk::buat_kategori(db, "Minuman").await.unwrap();
    let mut data = data_produk("Teh botol", 10_000);
    data.kategori_id = Some(minuman);
    let teh = produk::buat(db, &data, 100, pemilik).await.unwrap();
    let roti = buat_produk(db, "Roti", 5_000, 100, pemilik).await;

    buat_transaksi(
        db,
        kasir1,
        &[(teh, 2)],
        bayar_tunai(20_000),
        wib(2026, 12, 3, 10, 0),
    )
    .await;
    let qris = InputBayar {
        diskon: 1_000,
        metode_bayar: MetodeBayar::Qris,
        dibayar: None,
    };
    let t2 = buat_transaksi(db, kasir2, &[(roti, 3)], qris, wib(2026, 12, 4, 0, 30)).await;
    buat_transaksi(
        db,
        kasir1,
        &[(teh, 1), (roti, 1)],
        bayar_tunai(20_000),
        wib(2026, 12, 4, 9, 0),
    )
    .await;
    let t4 = buat_transaksi(
        db,
        kasir1,
        &[(teh, 5)],
        bayar_tunai(50_000),
        wib(2026, 12, 4, 12, 0),
    )
    .await;
    transaksi::batalkan(
        db,
        t4,
        "Salah input",
        &sebagai(pemilik, Peran::Pemilik),
        Utc::now(),
    )
    .await
    .unwrap();

    Data { teh, t2 }
}

fn periode(dari: &str, sampai: &str) -> Periode {
    Periode::baru(
        waktu::parse_tanggal(dari).unwrap(),
        waktu::parse_tanggal(sampai).unwrap(),
    )
    .unwrap()
}

#[sqlx::test]
async fn ringkasan_hanya_menghitung_transaksi_selesai(db: PgPool) {
    let data = siapkan(&db).await;
    let r = laporan::ringkasan(&db, &periode("2026-12-03", "2026-12-04"), Jakarta)
        .await
        .unwrap();
    assert_eq!(
        r,
        RingkasanPenjualan {
            omzet: 49_000,
            jumlah_transaksi: 3,
            rata_rata: 16_333,
            laba_kotor: 9_000,
        }
    );
    // Stok teh: 100 − 2 − 1 − 5 + 5 (dibatalkan) = 97.
    assert_eq!(stok_produk(&db, data.teh).await, 97);
    assert_eq!(total_mutasi(&db, data.teh).await, 97);
}

#[sqlx::test]
async fn transaksi_00_30_wib_masuk_tanggal_lokal(db: PgPool) {
    siapkan(&db).await;
    let tgl3 = laporan::ringkasan(&db, &periode("2026-12-03", "2026-12-03"), Jakarta)
        .await
        .unwrap();
    let tgl4 = laporan::ringkasan(&db, &periode("2026-12-04", "2026-12-04"), Jakarta)
        .await
        .unwrap();
    assert_eq!((tgl3.omzet, tgl3.jumlah_transaksi), (20_000, 1));
    assert_eq!((tgl4.omzet, tgl4.jumlah_transaksi), (29_000, 2));

    let harian = laporan::per_hari(&db, &periode("2026-12-02", "2026-12-05"), Jakarta)
        .await
        .unwrap();
    let ringkas: Vec<(String, i64, i64, i64)> = harian
        .iter()
        .map(|h| {
            (
                h.tanggal.to_string(),
                h.omzet,
                h.jumlah_transaksi,
                h.laba_kotor,
            )
        })
        .collect();
    assert_eq!(
        ringkas,
        vec![
            ("2026-12-02".to_string(), 0, 0, 0),
            ("2026-12-03".to_string(), 20_000, 1, 4_000),
            ("2026-12-04".to_string(), 29_000, 2, 5_000),
            ("2026-12-05".to_string(), 0, 0, 0),
        ]
    );
    // Jumlah per hari sama dengan ringkasan periode.
    let total: i64 = harian.iter().map(|h| h.omzet).sum();
    assert_eq!(total, 49_000);
}

#[sqlx::test]
async fn produk_terlaris_kategori_dan_metode(db: PgPool) {
    siapkan(&db).await;
    let p = periode("2026-12-03", "2026-12-04");

    let terlaris = laporan::produk_terlaris(&db, &p, Jakarta, 5).await.unwrap();
    let ringkas: Vec<(&str, i64, i64)> = terlaris
        .iter()
        .map(|t| (t.nama.as_str(), t.jumlah, t.nilai))
        .collect();
    assert_eq!(ringkas, vec![("Roti", 4, 20_000), ("Teh botol", 3, 30_000)]);

    let kategori = laporan::per_kategori(&db, &p, Jakarta).await.unwrap();
    let baris: Vec<(&str, i64)> = kategori
        .baris
        .iter()
        .map(|k| (k.nama_kategori.as_str(), k.nilai))
        .collect();
    assert_eq!(baris, vec![("Minuman", 30_000), ("Tanpa kategori", 20_000)]);
    assert_eq!(kategori.diskon, 1_000);
    assert_eq!(kategori.total, 49_000, "Σ kategori − diskon = omzet");

    let metode = laporan::per_metode(&db, &p, Jakarta).await.unwrap();
    let baris: Vec<(MetodeBayar, i64, i64)> = metode
        .iter()
        .map(|m| (m.metode_bayar, m.jumlah_transaksi, m.nilai))
        .collect();
    assert_eq!(
        baris,
        vec![
            (MetodeBayar::Tunai, 2, 35_000),
            (MetodeBayar::Qris, 1, 14_000)
        ]
    );
}

#[sqlx::test]
async fn laporan_kosong_tanpa_pembagian_nol(db: PgPool) {
    let r = laporan::ringkasan(&db, &periode("2026-12-01", "2026-12-31"), Jakarta)
        .await
        .unwrap();
    assert_eq!(r, RingkasanPenjualan::default());
    let kategori = laporan::per_kategori(&db, &periode("2026-12-01", "2026-12-31"), Jakarta)
        .await
        .unwrap();
    assert!(kategori.baris.is_empty());
    assert_eq!(kategori.total, 0);
}

#[sqlx::test]
async fn halaman_laporan_menampilkan_angka_periode(db: PgPool) {
    siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;

    let respons = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan?dari=2026-12-03&sampai=2026-12-04",
            &cookie,
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    for teks in [
        "Rp49.000",
        "Rp16.333",
        "Rp9.000",
        "Tanpa kategori",
        "QRIS",
        "04/12/2026",
    ] {
        assert!(respons.body.contains(teks), "{teks}");
    }
    assert!(
        respons
            .body
            .contains("/laporan/penjualan.csv?dari=2026-12-03&#38;sampai=2026-12-04")
    );

    let terlalu_lama = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan?dari=2025-01-01&sampai=2026-12-04",
            &cookie,
        ),
    )
    .await;
    assert_eq!(terlalu_lama.status, StatusCode::OK);
    assert!(
        terlalu_lama
            .body
            .contains("Rentang laporan paling lama 366 hari")
    );
}

#[sqlx::test]
async fn ekspor_csv_untuk_excel_indonesia(db: PgPool) {
    let data = siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;

    let respons = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan.csv?dari=2026-12-03&sampai=2026-12-04",
            &cookie,
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(
        respons.header("content-type"),
        Some("text/csv; charset=utf-8")
    );
    assert_eq!(
        respons.header("content-disposition"),
        Some("attachment; filename=\"penjualan_2026-12-03_2026-12-04.csv\"")
    );
    assert!(respons.body.starts_with('\u{feff}'), "diawali BOM UTF-8");

    let baris: Vec<&str> = respons
        .body
        .trim_start_matches('\u{feff}')
        .lines()
        .collect();
    assert_eq!(
        baris[0],
        "Tanggal;Nomor;Kasir;Metode;Subtotal;Diskon;Total;Laba kotor"
    );
    assert_eq!(baris.len(), 4, "3 transaksi selesai, yang batal tidak ikut");
    assert_eq!(
        baris[2],
        format!(
            "04/12/2026 00:30;TRX-20261204-{:06};Nama kasir2;QRIS;15000;1000;14000;2000",
            data.t2
        )
    );

    let salah = kirim(
        &app,
        get_dengan(
            "/laporan/penjualan.csv?dari=2026-12-05&sampai=2026-12-01",
            &cookie,
        ),
    )
    .await;
    assert_eq!(salah.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn dasbor_menampilkan_penjualan_hari_ini(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let mut data = data_produk("Kopi susu", 12_345);
    data.stok_minimum = 50;
    let kopi = produk::buat(&db, &data, 10, pemilik).await.unwrap();
    buat_transaksi(&db, pemilik, &[(kopi, 1)], bayar_tunai(20_000), Utc::now()).await;

    let respons = kirim(&app, get_dengan("/dasbor", &cookie)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Omzet hari ini"));
    assert!(respons.body.contains("Rp12.345"));
    assert!(respons.body.contains("style=\"width: 100%\""));
    // Produk terlaris dan stok menipis (stok 9 di bawah minimum 50).
    assert!(respons.body.contains("Kopi susu"));
    assert!(respons.body.contains("Catat barang masuk"));

    assert_eq!(
        kirim(&app, get_dengan("/dasbor", &cookie_kasir))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn laporan_khusus_pemilik(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    for uri in ["/laporan/penjualan", "/laporan/penjualan.csv"] {
        assert_eq!(
            kirim(&app, get_dengan(uri, &cookie_kasir)).await.status,
            StatusCode::FORBIDDEN,
            "{uri}"
        );
        assert_eq!(
            kirim(&app, get(uri)).await.header("location"),
            Some("/login")
        );
    }
}
