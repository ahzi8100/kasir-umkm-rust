//! Tes Tahap 2: kelola pengguna oleh pemilik.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::{auth, pengguna};
use sqlx::PgPool;

#[sqlx::test]
async fn pemilik_menambah_kasir(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let body = "username=Kasir.Pagi&nama=Siti&password=password-kasir&peran=kasir";
    let respons = kirim(&app, post_form("/pengguna", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);
    assert_eq!(
        respons.header("location"),
        Some("/pengguna?pesan=pengguna-dibuat")
    );

    let respons = kirim(&app, get_dengan("/pengguna?pesan=pengguna-dibuat", &cookie)).await;
    assert!(
        respons.body.contains("kasir.pagi"),
        "username disimpan huruf kecil"
    );
    assert!(respons.body.contains("Akun berhasil dibuat."));

    // Kasir baru bisa login.
    assert!(
        auth::login(&db, "kasir.pagi", "password-kasir", Utc::now(), 12)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn form_pengguna_menampilkan_error_per_field(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let body = "username=ab&nama=&password=pendek&peran=admin";
    let respons = kirim(&app, post_form("/pengguna", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Username harus 3–32 karakter"));
    assert!(respons.body.contains("Wajib diisi"));
    assert!(respons.body.contains("Password minimal 8 karakter"));
    assert!(respons.body.contains("Pilih peran"));
    // Isian pengguna tidak hilang.
    assert!(respons.body.contains("value=\"ab\""));
}

#[sqlx::test]
async fn username_duplikat_menampilkan_pesan_ramah(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let body = "username=pemilik&nama=Lain&password=password-lain&peran=kasir";
    let respons = kirim(&app, post_form("/pengguna", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Username sudah dipakai"));
}

#[sqlx::test]
async fn menonaktifkan_kasir_langsung_memutus_sesinya(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (kasir_id, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);

    let uri = format!("/pengguna/{kasir_id}/aktif");
    let respons = kirim(&app, post_form(&uri, "aktif=false", Some(&cookie_pemilik))).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.header("location"), Some("/login"));
    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sesi WHERE pengguna_id = $1")
        .bind(kasir_id)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);
}

#[sqlx::test]
async fn aksi_aktif_lewat_htmx_mengirim_baris_saja(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let kasir_id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;

    let uri = format!("/pengguna/{kasir_id}/aktif");
    let respons = kirim(&app, htmx(post_form(&uri, "aktif=false", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.trim_start().starts_with("<tr"));
    assert!(respons.body.contains("Nonaktif"));
    assert!(
        !respons.body.contains("<html"),
        "partial, bukan halaman penuh"
    );

    let respons = kirim(&app, htmx(post_form(&uri, "aktif=true", Some(&cookie)))).await;
    assert!(respons.body.contains("badge-aktif"));
}

#[sqlx::test]
async fn pemilik_tidak_bisa_menonaktifkan_diri_sendiri(db: PgPool) {
    let app = app_tes(db.clone());
    let (pemilik_id, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    let uri = format!("/pengguna/{pemilik_id}/aktif");
    let respons = kirim(&app, post_form(&uri, "aktif=false", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        respons
            .body
            .contains("tidak bisa menonaktifkan akun sendiri")
    );

    // Lewat htmx: status 200 dan pesan diarahkan ke #pesan-htmx.
    let respons = kirim(&app, htmx(post_form(&uri, "aktif=false", Some(&cookie)))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-retarget"), Some("#pesan-htmx"));
}

#[sqlx::test]
async fn selalu_ada_minimal_satu_pemilik_aktif(db: PgPool) {
    let pemilik_id = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    let kasir_id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;

    // Andaikan pemeriksaan peran di rute terlewati, service tetap menolak.
    let hasil = pengguna::atur_aktif(&db, kasir_id, pemilik_id, false).await;
    assert!(
        matches!(hasil, Err(AppError::Konflik(pesan)) if pesan.contains("minimal satu pemilik"))
    );

    // Dengan dua pemilik aktif, salah satunya boleh dinonaktifkan.
    let pemilik2 = buat_pengguna(&db, "pemilik2", Peran::Pemilik).await;
    assert!(
        pengguna::atur_aktif(&db, pemilik_id, pemilik2, false)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn reset_password_oleh_pemilik_menghapus_sesi_target(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (kasir_id, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let uri = format!("/pengguna/{kasir_id}/reset-password");
    let respons = kirim(
        &app,
        post_form(&uri, "password_baru=pendek", Some(&cookie_pemilik)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);

    let respons = kirim(
        &app,
        post_form(
            &uri,
            "password_baru=password-baru-kasir",
            Some(&cookie_pemilik),
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.header("location"), Some("/login"));
    assert!(
        auth::login(&db, "kasir1", "password-baru-kasir", Utc::now(), 12)
            .await
            .is_ok()
    );
}
