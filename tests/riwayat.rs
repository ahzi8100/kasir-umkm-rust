//! Tes Tahap 6: riwayat transaksi, detail, dan pembatalan.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::transaksi::StatusTransaksi;
use kasir_umkm::services::transaksi::{self, FilterTransaksi};
use sqlx::PgPool;

struct Data {
    pemilik: i64,
    kasir1: i64,
    kasir2: i64,
    teh: i64,
    t1: i64,
    t2: i64,
}

async fn siapkan(db: &PgPool) -> Data {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir1 = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let kasir2 = buat_pengguna(db, "kasir2", Peran::Kasir).await;
    let teh = buat_produk(db, "Teh botol", 10_000, 20, pemilik).await;
    let t1 = buat_transaksi(
        db,
        kasir1,
        &[(teh, 2)],
        bayar_tunai(20_000),
        wib(2026, 12, 3, 10, 0),
    )
    .await;
    let t2 = buat_transaksi(
        db,
        kasir2,
        &[(teh, 3)],
        bayar_tunai(30_000),
        wib(2026, 12, 4, 0, 30),
    )
    .await;
    Data {
        pemilik,
        kasir1,
        kasir2,
        teh,
        t1,
        t2,
    }
}

#[sqlx::test]
async fn pembatalan_mengembalikan_stok_dan_tidak_bisa_diulang(db: PgPool) {
    let d = siapkan(&db).await;
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);
    assert_eq!(stok_produk(&db, d.teh).await, 15);

    transaksi::batalkan(
        &db,
        d.t1,
        "  Salah input  ",
        &pemilik,
        wib(2026, 12, 4, 8, 0),
    )
    .await
    .unwrap();
    assert_eq!(stok_produk(&db, d.teh).await, 17);
    assert_eq!(total_mutasi(&db, d.teh).await, 17);

    let t = transaksi::ambil(&db, d.t1, &pemilik).await.unwrap();
    assert_eq!(t.status, StatusTransaksi::Batal);
    assert_eq!(t.alasan_batal.as_deref(), Some("Salah input"));
    assert_eq!(t.dibatalkan_oleh, Some(d.pemilik));
    assert_eq!(t.dibatalkan_pada, Some(wib(2026, 12, 4, 8, 0)));

    let mutasi: (i32, Option<i64>) =
        sqlx::query_as("SELECT jumlah, transaksi_id FROM mutasi_stok WHERE jenis = 'pembatalan'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(mutasi, (2, Some(d.t1)));

    // Membatalkan dua kali: Konflik, dan stok tidak bertambah lagi.
    let lagi = transaksi::batalkan(&db, d.t1, "Lagi", &pemilik, Utc::now()).await;
    assert!(matches!(lagi, Err(AppError::Konflik(_))));
    assert_eq!(stok_produk(&db, d.teh).await, 17);
}

#[sqlx::test]
async fn pembatalan_bersamaan_hanya_satu_yang_berhasil(db: PgPool) {
    let d = siapkan(&db).await;
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);
    let (a, b) = tokio::join!(
        transaksi::batalkan(&db, d.t2, "A", &pemilik, Utc::now()),
        transaksi::batalkan(&db, d.t2, "B", &pemilik, Utc::now()),
    );
    assert!(a.is_ok() != b.is_ok(), "a={a:?} b={b:?}");
    assert_eq!(stok_produk(&db, d.teh).await, 18);
}

#[sqlx::test]
async fn aturan_pembatalan(db: PgPool) {
    let d = siapkan(&db).await;
    let kasir = sebagai(d.kasir1, Peran::Kasir);
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);

    let hasil = transaksi::batalkan(&db, d.t1, "Saya kasirnya", &kasir, Utc::now()).await;
    assert!(matches!(hasil, Err(AppError::Terlarang)));
    let hasil = transaksi::batalkan(&db, d.t1, "   ", &pemilik, Utc::now()).await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
    let hasil = transaksi::batalkan(&db, 999_999, "x", &pemilik, Utc::now()).await;
    assert!(matches!(hasil, Err(AppError::TidakDitemukan)));
    assert_eq!(stok_produk(&db, d.teh).await, 15);
}

#[sqlx::test]
async fn batal_lewat_htmx(db: PgPool) {
    let d = siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let cookie_kasir = login(&app, "kasir1").await;
    let uri = format!("/transaksi/{}/batal", d.t1);

    // Kasir tidak boleh membatalkan, walaupun transaksinya sendiri.
    let respons = kirim(&app, htmx(post_form(&uri, "alasan=x", Some(&cookie_kasir)))).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    // Alasan kosong: pesan di #pesan-htmx dengan status 200.
    let respons = kirim(&app, htmx(post_form(&uri, "alasan=", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-htmx"));
    assert!(respons.body.contains("Alasan pembatalan"));

    let respons = kirim(
        &app,
        htmx(post_form(&uri, "alasan=Pelanggan+batal", Some(&cookie))),
    )
    .await;
    let tujuan = format!("/transaksi/{}?pesan=transaksi-dibatalkan", d.t1);
    assert_eq!(respons.header("hx-redirect"), Some(tujuan.as_str()));

    let detail = kirim(&app, get_dengan(&tujuan, &cookie)).await;
    assert!(detail.body.contains("DIBATALKAN"));
    assert!(detail.body.contains("Pelanggan batal"));
    assert!(detail.body.contains("stok dikembalikan"));
    assert!(!detail.body.contains("Batalkan transaksi</button>"));

    let struk = kirim(
        &app,
        get_dengan(&format!("/transaksi/{}/struk", d.t1), &cookie),
    )
    .await;
    assert!(struk.body.contains("DIBATALKAN"));

    // Form biasa (tanpa htmx) setelah batal: Konflik sebagai halaman 422.
    let respons = kirim(&app, post_form(&uri, "alasan=Lagi", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("sudah dibatalkan"));
}

#[sqlx::test]
async fn kasir_hanya_melihat_transaksinya_sendiri(db: PgPool) {
    let d = siapkan(&db).await;
    let app = app_tes(db.clone());
    let cookie_kasir = login(&app, "kasir1").await;
    let cookie = login(&app, "pemilik").await;

    let respons = kirim(&app, get_dengan("/transaksi", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains(&format!("/transaksi/{}\"", d.t1)));
    assert!(!respons.body.contains(&format!("/transaksi/{}\"", d.t2)));

    // Mengirim filter kasir lain tetap hanya menampilkan transaksinya sendiri.
    let uri = format!("/transaksi?kasir={}", d.kasir2);
    let respons = kirim(&app, get_dengan(&uri, &cookie_kasir)).await;
    assert!(!respons.body.contains(&format!("/transaksi/{}\"", d.t2)));

    for uri in [
        format!("/transaksi/{}", d.t2),
        format!("/transaksi/{}/struk", d.t2),
    ] {
        assert_eq!(
            kirim(&app, get_dengan(&uri, &cookie_kasir)).await.status,
            StatusCode::NOT_FOUND,
            "{uri}"
        );
        assert_eq!(
            kirim(&app, get_dengan(&uri, &cookie)).await.status,
            StatusCode::OK
        );
    }

    // Detail: kasir tidak melihat laba kotor; pemilik melihat.
    let uri = format!("/transaksi/{}", d.t1);
    let milik_kasir = kirim(&app, get_dengan(&uri, &cookie_kasir)).await;
    assert_eq!(milik_kasir.status, StatusCode::OK);
    assert!(!milik_kasir.body.contains("Laba kotor"));
    assert!(!milik_kasir.body.contains("Batalkan transaksi"));
    let milik_pemilik = kirim(&app, get_dengan(&uri, &cookie)).await;
    assert!(milik_pemilik.body.contains("Laba kotor"));
    assert!(milik_pemilik.body.contains("Rp4.000"));
    assert!(milik_pemilik.body.contains("Batalkan transaksi"));
}

#[sqlx::test]
async fn filter_riwayat_tanggal_kasir_dan_status(db: PgPool) {
    let d = siapkan(&db).await;
    let pemilik = sebagai(d.pemilik, Peran::Pemilik);
    transaksi::batalkan(&db, d.t1, "Uji", &pemilik, Utc::now())
        .await
        .unwrap();

    let id = |h: kasir_umkm::models::Halaman<kasir_umkm::models::transaksi::Transaksi>| {
        h.isi.into_iter().map(|t| t.id).collect::<Vec<_>>()
    };

    let semua = transaksi::daftar(&db, &FilterTransaksi::default(), &pemilik, 1)
        .await
        .unwrap();
    assert_eq!(id(semua), vec![d.t2, d.t1], "terbaru lebih dulu");

    let tanggal = waktu_hari("2026-12-04");
    let f = FilterTransaksi {
        dari: Some(tanggal.0),
        sampai: Some(tanggal.1),
        ..FilterTransaksi::default()
    };
    assert_eq!(
        id(transaksi::daftar(&db, &f, &pemilik, 1).await.unwrap()),
        vec![d.t2]
    );

    let f = FilterTransaksi {
        kasir_id: Some(d.kasir1),
        ..FilterTransaksi::default()
    };
    assert_eq!(
        id(transaksi::daftar(&db, &f, &pemilik, 1).await.unwrap()),
        vec![d.t1]
    );

    let f = FilterTransaksi {
        status: Some(StatusTransaksi::Selesai),
        ..FilterTransaksi::default()
    };
    assert_eq!(
        id(transaksi::daftar(&db, &f, &pemilik, 1).await.unwrap()),
        vec![d.t2]
    );

    // Lewat halaman: filter tanggal memakai tanggal lokal WIB.
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let respons = kirim(
        &app,
        get_dengan("/transaksi?dari=2026-12-04&sampai=2026-12-04", &cookie),
    )
    .await;
    assert!(respons.body.contains("04/12/2026 00:30"));
    assert!(!respons.body.contains("03/12/2026 10:00"));
    let respons = kirim(&app, get_dengan("/transaksi?status=batal", &cookie)).await;
    assert!(respons.body.contains("badge-batal"));
    assert!(!respons.body.contains("badge-selesai"));
}

fn waktu_hari(tanggal: &str) -> (chrono::DateTime<Utc>, chrono::DateTime<Utc>) {
    let t = kasir_umkm::util::waktu::parse_tanggal(tanggal).unwrap();
    kasir_umkm::util::waktu::rentang_utc(t, t, chrono_tz::Asia::Jakarta)
}
