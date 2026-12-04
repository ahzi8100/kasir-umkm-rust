//! Helper bersama untuk tes integrasi.
//!
//! Setiap file di `tests/` dikompilasi sebagai crate terpisah dan tidak semua
//! memakai setiap helper, jadi peringatan "fungsi tidak dipakai" dimatikan.
#![allow(dead_code)]

use std::path::PathBuf;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

use kasir_umkm::config::Config;
use kasir_umkm::{AppState, buat_app};

/// Konfigurasi untuk tes. `DATABASE_URL` tidak dipakai karena pool sudah
/// diberikan oleh `#[sqlx::test]`.
pub fn config_tes() -> Config {
    Config {
        database_url: String::new(),
        alamat_server: "127.0.0.1:0".parse().unwrap(),
        base_url: "http://localhost:3000".to_string(),
        zona_waktu: chrono_tz::Asia::Jakarta,
        lama_sesi_jam: 12,
        cookie_secure: false,
        pemilik_username: None,
        pemilik_password: None,
        static_dir: PathBuf::from("static"),
    }
}

pub fn buat_state(db: PgPool) -> AppState {
    AppState::baru(db, config_tes())
}

pub fn app_tes(db: PgPool) -> Router {
    buat_app(buat_state(db))
}

/// Hasil request HTTP dalam bentuk yang mudah diperiksa.
pub struct Respons {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Respons {
    pub fn header(&self, nama: &str) -> Option<&str> {
        self.headers.get(nama).and_then(|v| v.to_str().ok())
    }
}

/// Mengirim satu request ke aplikasi tanpa membuka port jaringan.
///
/// `oneshot` memanggil router sekali seperti server sungguhan memanggilnya.
pub async fn kirim(app: &Router, request: Request<Body>) -> Respons {
    let respons = app.clone().oneshot(request).await.unwrap();
    let status = respons.status();
    let headers = respons.headers().clone();
    let bytes = respons.into_body().collect().await.unwrap().to_bytes();
    Respons {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).to_string(),
    }
}

/// Request GET sederhana.
pub fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}
