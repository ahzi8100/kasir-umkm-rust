//! Tes Tahap 1: beranda, health check, file statis, dan halaman 404.

mod common;

use axum::http::StatusCode;
use common::{app_tes, get, kirim};
use sqlx::PgPool;

#[sqlx::test]
async fn health_membalas_ok_jika_database_hidup(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/health")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert_eq!(respons.body, "OK");
}

#[sqlx::test]
async fn health_membalas_503_jika_database_mati(db: PgPool) {
    let app = app_tes(db.clone());
    // Menutup pool meniru database yang tidak bisa dihubungi.
    db.close().await;
    let respons = kirim(&app, get("/health")).await;
    assert_eq!(respons.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[sqlx::test]
async fn file_statis_bisa_diunduh(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/static/vendor/htmx.min.js")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("htmx"));
}

#[sqlx::test]
async fn rute_tidak_dikenal_menampilkan_halaman_404(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/tidak-ada")).await;
    assert_eq!(respons.status, StatusCode::NOT_FOUND);
    assert!(respons.body.contains("tidak ditemukan"));
}
