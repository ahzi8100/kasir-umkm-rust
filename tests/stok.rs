//! Tes Tahap 4: barang masuk, stok opname, riwayat mutasi, stok menipis.

mod common;

use axum::http::StatusCode;
use chrono::{TimeZone, Utc};
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::stok::JenisMutasi;
use kasir_umkm::services::produk;
use kasir_umkm::services::stok::{self, FilterMutasi, HasilPenyesuaian};
use kasir_umkm::util::waktu;
use sqlx::PgPool;

/// Memeriksa invarian: stok = Σ mutasi, dan setiap `stok_setelah` sama dengan
/// jumlah berjalan mutasi sampai baris itu.
async fn periksa_invarian(db: &PgPool, produk_id: i64) {
    assert_eq!(
        i64::from(stok_produk(db, produk_id).await),
        total_mutasi(db, produk_id).await,
        "stok harus sama dengan jumlah seluruh mutasi"
    );
    let baris: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT jumlah, stok_setelah FROM mutasi_stok WHERE produk_id = $1 ORDER BY id",
    )
    .bind(produk_id)
    .fetch_all(db)
    .await
    .unwrap();
    let mut berjalan = 0;
    for (jumlah, stok_setelah) in baris {
        berjalan += jumlah;
        assert_eq!(stok_setelah, berjalan);
    }
}

#[sqlx::test]
async fn invarian_stok_setelah_operasi_campuran(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kasir = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Gula pasir 1 kg", 18000, 10, pemilik).await;

    stok::barang_masuk(&db, id, 5, None, "Supplier A", kasir)
        .await
        .unwrap();
    let hasil = stok::sesuaikan_stok(&db, id, 12, "Rusak 3", pemilik)
        .await
        .unwrap();
    assert_eq!(
        hasil,
        HasilPenyesuaian::Disesuaikan {
            selisih: -3,
            stok_setelah: 12
        }
    );
    stok::barang_masuk(&db, id, 7, Some(16500), "", kasir)
        .await
        .unwrap();

    let mut tx = db.begin().await.unwrap();
    stok::ubah_stok(&mut tx, id, -4, JenisMutasi::Penjualan, None, kasir, "")
        .await
        .unwrap();
    tx.commit().await.unwrap();

    // Penjualan yang melebihi stok gagal dan tidak meninggalkan jejak.
    let mut tx = db.begin().await.unwrap();
    assert!(
        stok::ubah_stok(&mut tx, id, -100, JenisMutasi::Penjualan, None, kasir, "")
            .await
            .is_err()
    );
    drop(tx);

    let hasil = stok::sesuaikan_stok(&db, id, 15, "Hitung ulang", pemilik)
        .await
        .unwrap();
    assert_eq!(hasil, HasilPenyesuaian::TidakBerubah);

    assert_eq!(stok_produk(&db, id).await, 15);
    periksa_invarian(&db, id).await;
    assert_eq!(produk::ambil(&db, id).await.unwrap().harga_beli, 16500);
}

#[sqlx::test]
async fn penyesuaian_selisih_nol_tidak_mencatat_apa_pun(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Beras 5 kg", 78000, 10, pemilik).await;
    let hasil = stok::sesuaikan_stok(&db, id, 10, "Cek rutin", pemilik)
        .await
        .unwrap();
    assert_eq!(hasil, HasilPenyesuaian::TidakBerubah);
    let jumlah: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mutasi_stok WHERE jenis = 'penyesuaian'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(jumlah, 0);

    // Lewat form, pemilik mendapat pesan "tidak ada perubahan".
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let body = format!("produk_id={id}&stok_fisik=10&alasan=Cek");
    let respons = kirim(&app, post_form("/stok/penyesuaian", &body, Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/stok/penyesuaian?pesan=stok-sama")
    );
}

#[sqlx::test]
async fn stok_fisik_negatif_dan_alasan_kosong_ditolak(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Telur ayam", 2500, 30, pemilik).await;

    let hasil = stok::sesuaikan_stok(&db, id, -1, "Salah", pemilik).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
    let hasil = stok::sesuaikan_stok(&db, id, 5, "  ", pemilik).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));

    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let body = format!("produk_id={id}&stok_fisik=-5&alasan=");
    let respons = kirim(&app, post_form("/stok/penyesuaian", &body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Harus antara 0 dan"));
    assert!(respons.body.contains("Wajib diisi"));
    assert_eq!(stok_produk(&db, id).await, 30);
}

#[sqlx::test]
async fn barang_masuk_menolak_jumlah_nol_dan_memperbarui_harga_beli_opsional(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Minyak goreng 1 L", 21000, 5, pemilik).await;
    let harga_awal = produk::ambil(&db, id).await.unwrap().harga_beli;

    assert!(matches!(
        stok::barang_masuk(&db, id, 0, None, "", pemilik).await,
        Err(AppError::Validasi(_))
    ));

    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let body = format!("produk_id={id}&jumlah=0&harga_beli=&catatan=");
    let respons = kirim(&app, post_form("/stok/masuk", &body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Harga beli kosong: harga lama tetap.
    let body = format!("produk_id={id}&jumlah=6&harga_beli=&catatan=Toko+grosir");
    let respons = kirim(&app, post_form("/stok/masuk", &body, Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/stok/masuk?pesan=stok-masuk")
    );
    let p = produk::ambil(&db, id).await.unwrap();
    assert_eq!((p.stok, p.harga_beli), (11, harga_awal));

    // Harga beli diisi: ikut diperbarui.
    let body = format!("produk_id={id}&jumlah=1&harga_beli=Rp+19.500&catatan=");
    kirim(&app, post_form("/stok/masuk", &body, Some(&cookie))).await;
    assert_eq!(produk::ambil(&db, id).await.unwrap().harga_beli, 19500);
}

#[sqlx::test]
async fn riwayat_mutasi_menampilkan_nama_pengguna_yang_benar(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Kopi sachet", 1500, 0, pemilik).await;

    let body = format!("produk_id={id}&jumlah=20&harga_beli=&catatan=Dari+agen");
    kirim(&app, post_form("/stok/masuk", &body, Some(&cookie_kasir))).await;
    let body = format!("produk_id={id}&stok_fisik=18&alasan=Sobek+2");
    kirim(
        &app,
        post_form("/stok/penyesuaian", &body, Some(&cookie_pemilik)),
    )
    .await;

    let respons = kirim(
        &app,
        get_dengan(&format!("/stok/mutasi?produk={id}"), &cookie_pemilik),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Nama kasir1"));
    assert!(respons.body.contains("Dari agen"));
    assert!(respons.body.contains("Nama pemilik"));
    assert!(respons.body.contains("Sobek 2"));
    assert!(respons.body.contains("-2"));

    let filter = FilterMutasi {
        produk_id: Some(id),
        jenis: Some(JenisMutasi::Masuk),
        ..FilterMutasi::default()
    };
    let hasil = stok::riwayat_mutasi(&db, &filter, 1).await.unwrap();
    assert_eq!(hasil.isi.len(), 1);
    assert_eq!(hasil.isi[0].nama_pengguna, "Nama kasir1");
}

#[sqlx::test]
async fn filter_tanggal_mutasi_memakai_zona_waktu_toko(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Roti tawar", 16000, 5, pemilik).await;
    // 3 Des 17.30 UTC = 4 Des 00.30 WIB.
    let waktu_mutasi = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
    sqlx::query("UPDATE mutasi_stok SET dibuat_pada = $1 WHERE produk_id = $2")
        .bind(waktu_mutasi)
        .bind(id)
        .execute(&db)
        .await
        .unwrap();

    let zona = chrono_tz::Asia::Jakarta;
    let cari = |tanggal: &str| {
        let t = waktu::parse_tanggal(tanggal).unwrap();
        let (dari, sampai) = waktu::rentang_utc(t, t, zona);
        FilterMutasi {
            dari: Some(dari),
            sampai: Some(sampai),
            ..FilterMutasi::default()
        }
    };
    let tanggal_4 = stok::riwayat_mutasi(&db, &cari("2026-12-04"), 1)
        .await
        .unwrap();
    assert_eq!(tanggal_4.isi.len(), 1);
    let tanggal_3 = stok::riwayat_mutasi(&db, &cari("2026-12-03"), 1)
        .await
        .unwrap();
    assert!(tanggal_3.isi.is_empty());

    // Lewat halaman, waktu ditampilkan dalam WIB.
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let respons = kirim(
        &app,
        get_dengan("/stok/mutasi?dari=2026-12-04&sampai=2026-12-04", &cookie),
    )
    .await;
    assert!(respons.body.contains("04/12/2026 00:30"));
}

#[sqlx::test]
async fn stok_menipis_hanya_produk_aktif_di_bawah_minimum(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, _) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("Gula pasir", 18000);
    data.stok_minimum = 10;
    produk::buat(&db, &data, 3, pemilik).await.unwrap();
    data.nama = "Tepung terigu".to_string();
    produk::buat(&db, &data, 10, pemilik).await.unwrap(); // sama dengan minimum
    data.nama = "Beras".to_string();
    produk::buat(&db, &data, 50, pemilik).await.unwrap();
    data.nama = "Produk lama".to_string();
    let lama = produk::buat(&db, &data, 1, pemilik).await.unwrap();
    produk::atur_aktif(&db, lama, false).await.unwrap();

    let daftar = stok::produk_menipis(&db).await.unwrap();
    let nama: Vec<&str> = daftar.iter().map(|p| p.nama.as_str()).collect();
    assert_eq!(nama, vec!["Gula pasir", "Tepung terigu"]);
    assert_eq!(daftar[0].kekurangan(), 7);

    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let respons = kirim(&app, get_dengan("/stok/menipis", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Gula pasir"));
    assert!(!respons.body.contains("Beras"));
}

#[sqlx::test]
async fn hak_akses_halaman_stok(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Korek api", 1000, 10, pemilik).await;

    for uri in ["/stok/masuk", "/stok/masuk?q=korek", "/stok/menipis"] {
        let respons = kirim(&app, get_dengan(uri, &cookie_kasir)).await;
        assert_eq!(respons.status, StatusCode::OK, "kasir {uri}");
    }
    let respons = kirim(
        &app,
        get_dengan(&format!("/stok/masuk?produk_id={id}"), &cookie_kasir),
    )
    .await;
    assert!(respons.body.contains("Jumlah masuk"));

    for uri in ["/stok/penyesuaian", "/stok/mutasi"] {
        let respons = kirim(&app, get_dengan(uri, &cookie_kasir)).await;
        assert_eq!(respons.status, StatusCode::FORBIDDEN, "kasir {uri}");
        let respons = kirim(&app, get_dengan(uri, &cookie_pemilik)).await;
        assert_eq!(respons.status, StatusCode::OK, "pemilik {uri}");
    }
    let body = format!("produk_id={id}&stok_fisik=1&alasan=x");
    let respons = kirim(
        &app,
        post_form("/stok/penyesuaian", &body, Some(&cookie_kasir)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    for uri in [
        "/stok/masuk",
        "/stok/penyesuaian",
        "/stok/mutasi",
        "/stok/menipis",
    ] {
        let respons = kirim(&app, get(uri)).await;
        assert_eq!(respons.header("location"), Some("/login"), "tamu {uri}");
    }
}
