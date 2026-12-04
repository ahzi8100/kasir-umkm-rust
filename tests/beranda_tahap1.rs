//! Tes beranda sementara Tahap 1.

mod common;

use axum::http::StatusCode;
use common::{app_tes, get, kirim};
use sqlx::PgPool;

#[sqlx::test]
async fn beranda_menampilkan_nama_toko(db: PgPool) {
    let app = app_tes(db);
    let respons = kirim(&app, get("/")).await;
    assert_eq!(respons.status, StatusCode::OK);
    assert!(respons.body.contains("Toko Saya"));
}
