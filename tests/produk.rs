//! Tes Tahap 3: kategori, produk, dan stok awal.

mod common;

use axum::http::StatusCode;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::models::stok::JenisMutasi;
use kasir_umkm::services::produk::{self, FilterKategori, FilterProduk, FilterStatus};
use kasir_umkm::services::stok;
use sqlx::PgPool;

fn filter(kata: &str) -> FilterProduk {
    FilterProduk {
        kata: kata.to_string(),
        kategori: FilterKategori::Semua,
        status: FilterStatus::Semua,
    }
}

#[sqlx::test]
async fn stok_awal_dicatat_sebagai_mutasi(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Mi instan goreng", 3500, 24, pemilik).await;

    assert_eq!(stok_produk(&db, id).await, 24);
    let mutasi: Vec<(String, i32, i32, i64)> = sqlx::query_as(
        "SELECT jenis, jumlah, stok_setelah, pengguna_id FROM mutasi_stok WHERE produk_id = $1",
    )
    .bind(id)
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(mutasi, vec![("stok_awal".to_string(), 24, 24, pemilik)]);
}

#[sqlx::test]
async fn stok_awal_nol_tidak_mencatat_mutasi(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Roti tawar", 16000, 0, pemilik).await;
    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mutasi_stok WHERE produk_id = $1")
        .bind(id)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);
}

#[sqlx::test]
async fn barcode_dipangkas_dan_kosong_menjadi_null(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("A", 1000);
    data.barcode = Some("   ".to_string());
    let a = produk::buat(&db, &data, 0, pemilik).await.unwrap();
    // Dua produk tanpa barcode boleh ada karena NULL tidak dianggap duplikat.
    data.nama = "B".to_string();
    let b = produk::buat(&db, &data, 0, pemilik).await.unwrap();
    data.nama = "C".to_string();
    data.barcode = Some(" 899123 ".to_string());
    let c = produk::buat(&db, &data, 0, pemilik).await.unwrap();

    for (id, harapan) in [(a, None), (b, None), (c, Some("899123".to_string()))] {
        let barcode: Option<String> =
            sqlx::query_scalar("SELECT barcode FROM produk WHERE id = $1")
                .bind(id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(barcode, harapan);
    }
}

#[sqlx::test]
async fn barcode_duplikat_menghasilkan_pesan_ramah(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let mut data = data_produk("Air mineral", 4000);
    data.barcode = Some("8990001".to_string());
    produk::buat(&db, &data, 0, pemilik).await.unwrap();

    data.nama = "Produk lain".to_string();
    let hasil = produk::buat(&db, &data, 5, pemilik).await;
    assert!(
        matches!(hasil, Err(AppError::Konflik(pesan)) if pesan == "Barcode sudah dipakai produk lain")
    );

    // Lewat form, pesan tampil di bawah field barcode dan isian tetap ada.
    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let body = "nama=Produk+lain&barcode=8990001&satuan=pcs&harga_jual=5000";
    let respons = kirim(&app, post_form("/produk", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Barcode sudah dipakai produk lain"));
    assert!(respons.body.contains("value=\"Produk lain\""));
}

#[sqlx::test]
async fn ubah_produk_tidak_mengubah_stok(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Gula pasir 1 kg", 18000, 10, pemilik).await;

    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    // Walaupun ada yang mengirim field stok, nilainya diabaikan.
    let body = "nama=Gula+pasir+1+kg&satuan=bungkus&harga_jual=19000&harga_beli=17000\
                &stok_minimum=5&stok_awal=999&stok=999";
    let respons = kirim(
        &app,
        post_form(&format!("/produk/{id}"), body, Some(&cookie)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let p = produk::ambil(&db, id).await.unwrap();
    assert_eq!(p.harga_jual, 19000);
    assert_eq!(p.satuan, "bungkus");
    assert_eq!(p.stok, 10);
    assert_eq!(total_mutasi(&db, id).await, 10);
}

#[sqlx::test]
async fn ubah_stok_menolak_stok_negatif_tanpa_mengubah_apa_pun(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Susu UHT", 6500, 3, pemilik).await;

    let mut tx = db.begin().await.unwrap();
    let hasil = stok::ubah_stok(&mut tx, id, -5, JenisMutasi::Penjualan, None, pemilik, "").await;
    assert!(matches!(hasil, Err(AppError::Konflik(pesan)) if pesan == "Stok Susu UHT tidak cukup"));
    tx.rollback().await.unwrap();

    assert_eq!(stok_produk(&db, id).await, 3);
    assert_eq!(total_mutasi(&db, id).await, 3);

    let mut tx = db.begin().await.unwrap();
    let hasil = stok::ubah_stok(&mut tx, id, 0, JenisMutasi::Masuk, None, pemilik, "").await;
    assert!(matches!(hasil, Err(AppError::Validasi(_))));
}

#[sqlx::test]
async fn hapus_kategori_membuat_produk_tanpa_kategori(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kategori = produk::buat_kategori(&db, "Minuman").await.unwrap();
    let mut data = data_produk("Teh kotak", 4500);
    data.kategori_id = Some(kategori);
    let id = produk::buat(&db, &data, 0, pemilik).await.unwrap();
    assert_eq!(
        produk::ambil(&db, id).await.unwrap().label_kategori(),
        "Minuman"
    );

    produk::hapus_kategori(&db, kategori).await.unwrap();
    let p = produk::ambil(&db, id).await.unwrap();
    assert_eq!(p.kategori_id, None);
    assert_eq!(p.label_kategori(), "Tanpa kategori");
}

#[sqlx::test]
async fn nama_kategori_harus_unik(db: PgPool) {
    produk::buat_kategori(&db, "Sembako").await.unwrap();
    let hasil = produk::buat_kategori(&db, "Sembako").await;
    assert!(matches!(hasil, Err(AppError::Konflik(_))));

    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let respons = kirim(&app, post_form("/kategori", "nama=Sembako", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Kategori dengan nama itu sudah ada"));

    let respons = kirim(&app, post_form("/kategori", "nama=Minuman", Some(&cookie))).await;
    assert_eq!(
        respons.header("location"),
        Some("/kategori?pesan=kategori-dibuat")
    );
}

#[sqlx::test]
async fn pencarian_produk_dengan_filter(db: PgPool) {
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let minuman = produk::buat_kategori(&db, "Minuman").await.unwrap();
    let mut data = data_produk("Air mineral 600 ml", 4000);
    data.kategori_id = Some(minuman);
    data.barcode = Some("8990059".to_string());
    produk::buat(&db, &data, 0, pemilik).await.unwrap();
    buat_produk(&db, "Mi instan goreng", 3500, 0, pemilik).await;
    let nonaktif = buat_produk(&db, "Mi instan kuah", 3200, 0, pemilik).await;
    produk::atur_aktif(&db, nonaktif, false).await.unwrap();

    let nama = |hasil: kasir_umkm::models::Halaman<kasir_umkm::models::produk::Produk>| {
        hasil.isi.into_iter().map(|p| p.nama).collect::<Vec<_>>()
    };

    assert_eq!(
        nama(produk::cari(&db, &filter("MI INSTAN"), 1).await.unwrap()).len(),
        2
    );
    assert_eq!(
        nama(produk::cari(&db, &filter("8990059"), 1).await.unwrap()),
        vec!["Air mineral 600 ml"]
    );

    let mut f = filter("");
    f.kategori = FilterKategori::Id(minuman);
    assert_eq!(
        nama(produk::cari(&db, &f, 1).await.unwrap()),
        vec!["Air mineral 600 ml"]
    );
    f.kategori = FilterKategori::TanpaKategori;
    assert_eq!(nama(produk::cari(&db, &f, 1).await.unwrap()).len(), 2);

    let mut f = filter("mi instan");
    f.status = FilterStatus::Aktif;
    assert_eq!(
        nama(produk::cari(&db, &f, 1).await.unwrap()),
        vec!["Mi instan goreng"]
    );
    f.status = FilterStatus::Nonaktif;
    assert_eq!(
        nama(produk::cari(&db, &f, 1).await.unwrap()),
        vec!["Mi instan kuah"]
    );

    // Karakter khusus ILIKE dicari apa adanya, bukan sebagai wildcard.
    assert!(
        produk::cari(&db, &filter("%"), 1)
            .await
            .unwrap()
            .isi
            .is_empty()
    );
}

#[sqlx::test]
async fn daftar_produk_dipaginasi_50_baris(db: PgPool) {
    buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    for i in 0..51 {
        sqlx::query("INSERT INTO produk (nama, harga_jual) VALUES ($1, 1000)")
            .bind(format!("Produk {i:02}"))
            .execute(&db)
            .await
            .unwrap();
    }
    let hal1 = produk::cari(&db, &filter(""), 1).await.unwrap();
    assert_eq!(hal1.isi.len(), 50);
    assert!(hal1.ada_berikutnya);
    let hal2 = produk::cari(&db, &filter(""), 2).await.unwrap();
    assert_eq!(hal2.isi.len(), 1);
    assert!(!hal2.ada_berikutnya);

    let app = app_tes(db.clone());
    let cookie = login(&app, "pemilik").await;
    let respons = kirim(&app, get_dengan("/produk", &cookie)).await;
    // Askama meng-escape `&` di atribut HTML menjadi `&#38;`.
    assert!(respons.body.contains("/produk?status=aktif&#38;hal=2"));
}

#[sqlx::test]
async fn pencarian_htmx_mengirim_tabel_saja(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    buat_produk(&db, "Kopi sachet", 1500, 10, pemilik).await;
    buat_produk(&db, "Teh kotak", 4500, 10, pemilik).await;

    let penuh = kirim(&app, get_dengan("/produk?q=kopi", &cookie)).await;
    assert!(penuh.body.contains("<html"));
    assert!(penuh.body.contains("Kopi sachet"));
    assert!(!penuh.body.contains("Teh kotak"));

    let sebagian = kirim(&app, htmx(get_dengan("/produk?q=kopi", &cookie))).await;
    assert_eq!(sebagian.status, StatusCode::OK);
    assert!(!sebagian.body.contains("<html"));
    assert!(sebagian.body.contains("Kopi sachet"));
    assert_eq!(sebagian.header("vary"), Some("HX-Request"));
}

#[sqlx::test]
async fn kasir_hanya_bisa_melihat_produk(db: PgPool) {
    let app = app_tes(db.clone());
    let pemilik = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Kopi sachet", 1500, 10, pemilik).await;
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/produk", &cookie)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Kopi sachet"));
    assert!(!respons.body.contains("Tambah produk"));
    assert!(
        !respons.body.contains("Harga beli"),
        "harga modal tidak tampil untuk kasir"
    );

    for uri in ["/produk/baru", &format!("/produk/{id}/ubah"), "/kategori"] {
        let respons = kirim(&app, get_dengan(uri, &cookie)).await;
        assert_eq!(respons.status, StatusCode::FORBIDDEN, "{uri}");
    }
    let respons = kirim(
        &app,
        post_form("/produk", "nama=x&satuan=pcs&harga_jual=1", Some(&cookie)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
    let respons = kirim(
        &app,
        post_form(&format!("/produk/{id}/aktif"), "aktif=false", Some(&cookie)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn nonaktifkan_produk_lewat_htmx(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let id = buat_produk(&db, "Korek api", 1000, 10, pemilik).await;

    let uri = format!("/produk/{id}/aktif");
    let respons = kirim(&app, htmx(post_form(&uri, "aktif=false", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.trim_start().starts_with("<tr"));
    assert!(respons.body.contains("badge-nonaktif"));
    assert!(!produk::ambil(&db, id).await.unwrap().aktif);
}

#[sqlx::test]
async fn form_produk_menampilkan_error_per_field(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let body = "nama=&satuan=pcs&harga_jual=abc&stok_awal=-1";
    let respons = kirim(&app, post_form("/produk", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Wajib diisi"));
    assert!(respons.body.contains("Harus berupa angka"));
    assert!(respons.body.contains("value=\"abc\""));
}
