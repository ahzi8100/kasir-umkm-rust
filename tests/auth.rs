//! Tes Tahap 2: login, sesi, bootstrap, dan hak akses (aturan 8.6).

mod common;

use axum::http::StatusCode;
use chrono::{TimeDelta, Utc};
use common::*;
use kasir_umkm::error::AppError;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::{auth, pengguna};
use sqlx::PgPool;

#[sqlx::test]
async fn bootstrap_membuat_pemilik_hanya_sekali(db: PgPool) {
    let dibuat = auth::bootstrap_pemilik(&db, Some("pemilik"), Some("password-awal"))
        .await
        .unwrap();
    assert!(dibuat);

    let lagi = auth::bootstrap_pemilik(&db, Some("pemilik2"), Some("password-awal"))
        .await
        .unwrap();
    assert!(!lagi, "start kedua tidak boleh membuat akun lagi");

    let daftar = pengguna::daftar(&db).await.unwrap();
    assert_eq!(daftar.len(), 1);
    assert_eq!(daftar[0].username, "pemilik");
    assert_eq!(daftar[0].peran, Peran::Pemilik);
}

#[sqlx::test]
async fn bootstrap_gagal_jika_tabel_kosong_tanpa_variabel(db: PgPool) {
    let hasil = auth::bootstrap_pemilik(&db, None, None).await;
    assert!(matches!(hasil, Err(AppError::Internal(pesan)) if pesan.contains("PEMILIK_USERNAME")));
}

#[sqlx::test]
async fn login_berhasil_memberi_cookie_aman_dan_hanya_hash_disimpan(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "pemilik", Peran::Pemilik).await;

    let body = format!("username=pemilik&password={PASSWORD_TES}");
    let respons = kirim(&app, post_form("/login", &body, None)).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    let set_cookie = respons.header("set-cookie").unwrap();
    assert!(set_cookie.starts_with("sesi="));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
    assert!(!set_cookie.contains("Secure"), "COOKIE_SECURE=false di tes");

    let token = set_cookie
        .split(';')
        .next()
        .unwrap()
        .trim_start_matches("sesi=");
    let tersimpan: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM sesi")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(tersimpan, vec![auth::hash_token(token)]);
    assert_ne!(tersimpan[0], token, "token mentah tidak boleh disimpan");
}

#[sqlx::test]
async fn login_gagal_selalu_menampilkan_pesan_umum(db: PgPool) {
    let app = app_tes(db.clone());
    let kasir_id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let pemilik_id = buat_pengguna(&db, "pemilik", Peran::Pemilik).await;
    pengguna::atur_aktif(&db, pemilik_id, kasir_id, false)
        .await
        .unwrap();

    let percobaan = [
        "username=pemilik&password=salah-sekali".to_string(),
        "username=tidakada&password=apa-saja-boleh".to_string(),
        format!("username=kasir1&password={PASSWORD_TES}"), // akun nonaktif
    ];
    for body in percobaan {
        let respons = kirim(&app, post_form("/login", &body, None)).await;
        assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(respons.body.contains(auth::PESAN_LOGIN_GAGAL), "{body}");
        assert!(respons.header("set-cookie").is_none());
    }
}

#[sqlx::test]
async fn login_tidak_peka_huruf_besar_username(db: PgPool) {
    buat_pengguna(&db, "budi", Peran::Kasir).await;
    let sesi = auth::login(&db, " Budi ", PASSWORD_TES, Utc::now(), 12).await;
    assert!(sesi.is_ok());
}

#[sqlx::test]
async fn sesi_kedaluwarsa_ditolak(db: PgPool) {
    let id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let dulu = Utc::now() - TimeDelta::hours(13);
    let token = auth::buat_sesi(&db, id, dulu, 12).await.unwrap();

    let hasil = auth::pengguna_dari_token(&db, &token, Utc::now())
        .await
        .unwrap();
    assert!(hasil.is_none());

    // Sesi yang sama masih sah jika "sekarang" belum lewat 12 jam.
    let masih_sah = auth::pengguna_dari_token(&db, &token, dulu + TimeDelta::hours(11))
        .await
        .unwrap();
    assert!(masih_sah.is_some());
}

#[sqlx::test]
async fn sesi_pengguna_nonaktif_ditolak(db: PgPool) {
    let id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let token = auth::buat_sesi(&db, id, Utc::now(), 12).await.unwrap();
    // Nonaktifkan langsung lewat SQL tanpa menghapus sesi, untuk memastikan
    // pemeriksaan `aktif` di query sesi juga bekerja.
    sqlx::query("UPDATE pengguna SET aktif = FALSE WHERE id = $1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    let hasil = auth::pengguna_dari_token(&db, &token, Utc::now())
        .await
        .unwrap();
    assert!(hasil.is_none());
}

#[sqlx::test]
async fn logout_menghapus_sesi_dan_cookie(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, post_form("/logout", "", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);
    assert_eq!(respons.header("location"), Some("/login?pesan=keluar"));
    let set_cookie = respons.header("set-cookie").unwrap();
    assert!(set_cookie.starts_with("sesi=;") || set_cookie.contains("Max-Age=0"));

    let jumlah: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sesi")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);

    // Cookie lama tidak bisa dipakai lagi.
    let respons = kirim(&app, get_dengan("/kasir", &cookie)).await;
    assert_eq!(respons.header("location"), Some("/login"));
}

#[sqlx::test]
async fn ganti_password_menghapus_sesi_lain_saja(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let cookie_laptop = login(&app, "kasir1").await;
    let cookie_hp = login(&app, "kasir1").await;

    let body = format!(
        "password_lama={PASSWORD_TES}&password_baru=password-baru-1&ulangi_password=password-baru-1"
    );
    let respons = kirim(
        &app,
        post_form("/akun/password", &body, Some(&cookie_laptop)),
    )
    .await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);

    // Sesi yang dipakai untuk mengganti tetap berlaku, sesi lain terputus.
    let respons = kirim(&app, get_dengan("/kasir", &cookie_laptop)).await;
    assert_eq!(respons.status, StatusCode::OK);
    let respons = kirim(&app, get_dengan("/kasir", &cookie_hp)).await;
    assert_eq!(respons.header("location"), Some("/login"));

    // Password baru berlaku.
    assert!(
        auth::login(&db, "kasir1", "password-baru-1", Utc::now(), 12)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn ganti_password_menolak_password_lama_salah_dan_konfirmasi_beda(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let body =
        "password_lama=bukan-ini&password_baru=password-baru-1&ulangi_password=password-baru-1";
    let respons = kirim(&app, post_form("/akun/password", body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Password lama salah"));

    let body = format!(
        "password_lama={PASSWORD_TES}&password_baru=password-baru-1&ulangi_password=beda-sekali"
    );
    let respons = kirim(&app, post_form("/akun/password", &body, Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(respons.body.contains("Tidak sama dengan password baru"));
    assert!(respons.body.contains("aria-invalid=\"true\""));
}

#[sqlx::test]
async fn sesi_kedaluwarsa_dibersihkan(db: PgPool) {
    let id = buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    let sekarang = Utc::now();
    auth::buat_sesi(&db, id, sekarang - TimeDelta::hours(20), 12)
        .await
        .unwrap();
    auth::buat_sesi(&db, id, sekarang, 12).await.unwrap();

    let terhapus = auth::bersihkan_sesi_kedaluwarsa(&db, sekarang)
        .await
        .unwrap();
    assert_eq!(terhapus, 1);
}

#[sqlx::test]
async fn tamu_diarahkan_ke_login(db: PgPool) {
    let app = app_tes(db);
    for uri in ["/", "/dasbor", "/kasir", "/pengguna", "/akun/password"] {
        let respons = kirim(&app, get(uri)).await;
        assert_eq!(respons.status, StatusCode::SEE_OTHER, "{uri}");
        assert_eq!(respons.header("location"), Some("/login"), "{uri}");
    }

    // Request htmx mendapat 200 + HX-Redirect, bukan redirect 303.
    let respons = kirim(&app, htmx(get("/pengguna"))).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.header("hx-redirect"), Some("/login"));
}

#[sqlx::test]
async fn beranda_mengarahkan_sesuai_peran(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_pemilik) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/", &cookie_pemilik)).await;
    assert_eq!(respons.header("location"), Some("/dasbor"));
    let respons = kirim(&app, get_dengan("/", &cookie_kasir)).await;
    assert_eq!(respons.header("location"), Some("/kasir"));

    let respons = kirim(&app, get_dengan("/dasbor", &cookie_pemilik)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Toko Saya"));
    assert!(respons.body.contains("href=\"/pengguna\""));

    let respons = kirim(&app, get_dengan("/kasir", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(
        !respons.body.contains("href=\"/pengguna\""),
        "navigasi kasir tidak menampilkan menu pemilik"
    );
}

#[sqlx::test]
async fn kasir_ke_rute_pemilik_mendapat_403(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    for uri in ["/pengguna", "/pengguna/baru", "/dasbor"] {
        let respons = kirim(&app, get_dengan(uri, &cookie)).await;
        assert_eq!(respons.status, StatusCode::FORBIDDEN, "{uri}");
        assert!(respons.body.contains("tidak punya akses"));
    }
    let respons = kirim(
        &app,
        post_form(
            "/pengguna",
            "username=x&nama=x&password=x&peran=kasir",
            Some(&cookie),
        ),
    )
    .await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn origin_berbeda_ditolak(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "pemilik", Peran::Pemilik).await;

    let body = format!("username=pemilik&password={PASSWORD_TES}");
    let mut request = post_form("/login", &body, None);
    request
        .headers_mut()
        .insert("origin", "https://situs-jahat.contoh".parse().unwrap());
    let respons = kirim(&app, request).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    // Origin yang sama dengan BASE_URL diterima.
    let mut request = post_form("/login", &body, None);
    request
        .headers_mut()
        .insert("origin", "http://localhost:3000".parse().unwrap());
    let respons = kirim(&app, request).await;
    assert_eq!(respons.status, StatusCode::SEE_OTHER);
}
