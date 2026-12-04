//! Tes Tahap 5 (HTTP): layar kasir, struk, dan pengaturan toko.

mod common;

use axum::http::StatusCode;
use common::*;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::transaksi;
use sqlx::PgPool;

#[sqlx::test]
async fn layar_kasir_menampilkan_keranjang_tersimpan(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Kopi sachet", 1_500, 10, kasir).await;
    isi_keranjang(&db, kasir, id, 3).await;

    let respons = kirim(&app, get_dengan("/kasir", &cookie)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("id=\"kotak-cari\""));
    assert!(respons.body.contains("id=\"form-bayar\""));
    assert!(respons.body.contains("Kopi sachet"));
    assert!(respons.body.contains("Rp4.500"));
}

#[sqlx::test]
async fn cari_hanya_produk_aktif_maksimal_20(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    for i in 0..25 {
        buat_produk(&db, &format!("Permen rasa {i:02}"), 500, 5, pemilik).await;
    }
    let nonaktif = buat_produk(&db, "Permen lama", 500, 5, pemilik).await;
    kasir_umkm::services::produk::atur_aktif(&db, nonaktif, false)
        .await
        .unwrap();
    buat_produk(&db, "Permen habis", 500, 0, pemilik).await;

    let respons = kirim(&app, htmx(get_dengan("/kasir/cari?q=permen", &cookie))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.body.matches("name=\"produk_id\"").count(), 20);
    assert!(!respons.body.contains("Permen lama"));
    // Produk stok 0 tetap tampil, tetapi tombolnya nonaktif.
    assert!(respons.body.contains("Permen habis"));
    assert!(respons.body.contains("disabled title=\"Stok habis\""));
}

#[sqlx::test]
async fn scan_barcode_cocok_masuk_keranjang(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let mut data = data_produk("Air mineral 600 ml", 4_000);
    data.barcode = Some("8990000000059".to_string());
    kasir_umkm::services::produk::buat(&db, &data, 10, kasir)
        .await
        .unwrap();

    let respons = kirim(
        &app,
        htmx(post_form("/kasir/scan", "q=8990000000059", Some(&cookie))),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#keranjang"));
    assert_eq!(respons.header("hx-reswap"), Some("outerHTML"));
    assert_eq!(respons.header("hx-trigger"), Some("keranjang-berubah"));
    assert!(respons.body.contains("id=\"keranjang\""));
    assert!(respons.body.contains("Air mineral 600 ml"));

    // Scan kedua menambah jumlah menjadi 2.
    kirim(
        &app,
        htmx(post_form("/kasir/scan", "q=8990000000059", Some(&cookie))),
    )
    .await;
    let isi = kasir_umkm::services::keranjang::isi(&db, kasir)
        .await
        .unwrap();
    assert_eq!(isi.baris[0].item.jumlah, 2);
}

#[sqlx::test]
async fn scan_tanpa_barcode_cocok_menampilkan_hasil_cari(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    buat_produk(&db, "Air mineral 600 ml", 4_000, 10, kasir).await;

    let respons = kirim(&app, htmx(post_form("/kasir/scan", "q=air", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), None);
    assert!(respons.body.contains("Air mineral 600 ml"));
    assert!(respons.body.contains("hx-post=\"/kasir/keranjang\""));
    assert!(
        kasir_umkm::services::keranjang::isi(&db, kasir)
            .await
            .unwrap()
            .kosong()
    );
}

#[sqlx::test]
async fn stok_kurang_dibalas_pesan_kasir_status_200(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Roti tawar", 16_000, 1, kasir).await;
    isi_keranjang(&db, kasir, id, 1).await;

    let body = format!("produk_id={id}");
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/keranjang", &body, Some(&cookie))),
    )
    .await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-kasir"));
    assert!(respons.body.contains("Stok tersisa 1"));

    // Tombol × (jumlah 0) menghapus item.
    let uri = format!("/kasir/keranjang/{id}");
    let respons = kirim(&app, htmx(post_form(&uri, "jumlah=0", Some(&cookie)))).await;
    assert!(respons.body.contains("Keranjang masih kosong"));
}

#[sqlx::test]
async fn ringkasan_menghitung_total_dan_kembalian(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Mi instan goreng", 3_500, 10, kasir).await;
    isi_keranjang(&db, kasir, id, 3).await;

    let body = "diskon=500&metode_bayar=tunai&dibayar=20.000";
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/ringkasan", body, Some(&cookie))),
    )
    .await;
    assert!(respons.body.contains("data-total=\"10000\""));
    assert!(respons.body.contains("Rp10.500")); // subtotal
    assert!(respons.body.contains("Rp10.000")); // total & kembalian

    let body = "diskon=&metode_bayar=tunai&dibayar=5000";
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/ringkasan", body, Some(&cookie))),
    )
    .await;
    assert!(respons.body.contains("Uang dibayar kurang Rp5.500"));

    let body = "diskon=99999&metode_bayar=qris&dibayar=";
    let respons = kirim(
        &app,
        htmx(post_form("/kasir/ringkasan", body, Some(&cookie))),
    )
    .await;
    assert!(
        respons
            .body
            .contains("Diskon tidak boleh melebihi subtotal")
    );
    assert!(!respons.body.contains("Kembalian"));
}

#[sqlx::test]
async fn bayar_lewat_htmx_diarahkan_ke_struk(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let id = buat_produk(&db, "Mi instan goreng", 3_500, 10, kasir).await;
    isi_keranjang(&db, kasir, id, 2).await;

    // Gagal: uang kurang → pesan di #pesan-kasir, keranjang utuh.
    let body = "diskon=0&metode_bayar=tunai&dibayar=5000";
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", body, Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-kasir"));
    assert!(respons.body.contains("Uang dibayar kurang Rp2.000"));

    // Isian diskon tidak valid juga dibalas pesan.
    let body = "diskon=1,5&metode_bayar=tunai&dibayar=10000";
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", body, Some(&cookie)))).await;
    assert!(respons.body.contains("Diskon:"));

    // Berhasil.
    let body = "diskon=0&metode_bayar=tunai&dibayar=10.000";
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", body, Some(&cookie)))).await;
    let tujuan = respons.header("hx-redirect").unwrap().to_string();
    assert!(
        tujuan.starts_with("/transaksi/") && tujuan.ends_with("/struk"),
        "{tujuan}"
    );

    let struk = kirim(&app, get_dengan(&tujuan, &cookie)).await;
    assert_eq!(struk.status, StatusCode::OK);
    assert!(struk.body.contains("Toko Saya"));
    assert!(struk.body.contains("Mi instan goreng"));
    assert!(struk.body.contains("2 x Rp3.500"));
    assert!(struk.body.contains("Rp3.000")); // kembalian
    assert!(struk.body.contains("Kasir: Nama kasir1"));
    assert!(!struk.body.contains("DIBATALKAN"));
}

#[sqlx::test]
async fn struk_milik_kasir_lain_404(db: PgPool) {
    let app = app_tes(db.clone());
    let (kasir1, _) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let (_, cookie2) = masuk_sebagai(&db, &app, "kasir2", Peran::Kasir).await;
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Kopi sachet", 1_500, 10, kasir1).await;
    isi_keranjang(&db, kasir1, id, 1).await;
    let trx = transaksi::bayar(
        &db,
        kasir1,
        &bayar_tunai(1_500),
        waktu_tes(),
        chrono_tz::Asia::Jakarta,
    )
    .await
    .unwrap();

    let uri = format!("/transaksi/{trx}/struk");
    assert_eq!(
        kirim(&app, get_dengan(&uri, &cookie2)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        kirim(&app, get_dengan(&uri, &cookie_pemilik)).await.status,
        StatusCode::OK
    );
    let tidak_ada = kirim(&app, get_dengan("/transaksi/999999/struk", &cookie_pemilik)).await;
    assert_eq!(tidak_ada.status, StatusCode::NOT_FOUND);

    // Struk transaksi batal menampilkan tanda DIBATALKAN.
    sqlx::query(
        "UPDATE transaksi SET status = 'batal', alasan_batal = 'Salah input',
             dibatalkan_oleh = kasir_id, dibatalkan_pada = now() WHERE id = $1",
    )
    .bind(trx)
    .execute(&db)
    .await
    .unwrap();
    let struk = kirim(&app, get_dengan(&uri, &cookie_pemilik)).await;
    assert!(struk.body.contains("DIBATALKAN"));
}

#[sqlx::test]
async fn pengaturan_toko_khusus_pemilik_dan_tampil_di_struk(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    assert_eq!(
        kirim(&app, get_dengan("/pengaturan", &cookie_kasir))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let body = "nama_toko=Warung+Bu+Sri&alamat=Jl.+Melati+5&telepon=0812&catatan_struk=Matur+nuwun&lebar_struk_mm=80";
    let respons = kirim(&app, post_form("/pengaturan", body, Some(&cookie_kasir))).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    let gagal = kirim(
        &app,
        post_form("/pengaturan", "nama_toko=&lebar_struk_mm=70", Some(&cookie)),
    )
    .await;
    assert_eq!(gagal.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(gagal.body.contains("Wajib diisi"));
    assert!(gagal.body.contains("Pilih 58 mm atau 80 mm"));

    let respons = kirim(&app, post_form("/pengaturan", body, Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/pengaturan?pesan=pengaturan-disimpan")
    );

    let id = buat_produk(&db, "Kopi sachet", 1_500, 10, pemilik).await;
    isi_keranjang(&db, pemilik, id, 1).await;
    let trx = transaksi::bayar(
        &db,
        pemilik,
        &bayar_tunai(2_000),
        waktu_tes(),
        chrono_tz::Asia::Jakarta,
    )
    .await
    .unwrap();
    let struk = kirim(
        &app,
        get_dengan(&format!("/transaksi/{trx}/struk"), &cookie),
    )
    .await;
    assert!(struk.body.contains("Warung Bu Sri"));
    assert!(struk.body.contains("Jl. Melati 5"));
    assert!(struk.body.contains("Matur nuwun"));
    assert!(struk.body.contains("class=\"lebar-80\""));
}

#[sqlx::test]
async fn rute_kasir_butuh_login(db: PgPool) {
    let app = app_tes(db.clone());
    for uri in ["/kasir", "/kasir/cari?q=a", "/transaksi/1/struk"] {
        let respons = kirim(&app, get(uri)).await;
        assert_eq!(respons.header("location"), Some("/login"), "{uri}");
    }
    let respons = kirim(&app, htmx(post_form("/kasir/bayar", "", None))).await;
    assert_eq!(respons.header("hx-redirect"), Some("/login"));
}
