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
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services::pengguna::{self, PenggunaBaru};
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

/// Request GET dengan cookie sesi.
pub fn get_dengan(uri: &str, cookie: &str) -> Request<Body> {
    Request::builder()
        .uri(uri)
        .header("cookie", cookie)
        .body(Body::empty())
        .unwrap()
}

/// Request POST berisi form (`application/x-www-form-urlencoded`).
pub fn post_form(uri: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

/// Menandai request seolah dikirim oleh htmx.
pub fn htmx(mut request: Request<Body>) -> Request<Body> {
    request
        .headers_mut()
        .insert("hx-request", "true".parse().unwrap());
    request
}

/// Password yang dipakai semua akun tes.
pub const PASSWORD_TES: &str = "password-rahasia";

/// Membuat akun dengan password `PASSWORD_TES`, mengembalikan id-nya.
pub async fn buat_pengguna(db: &PgPool, username: &str, peran: Peran) -> i64 {
    pengguna::buat(
        db,
        PenggunaBaru {
            username: username.to_string(),
            nama: format!("Nama {username}"),
            password: PASSWORD_TES.to_string(),
            peran,
        },
    )
    .await
    .unwrap()
}

/// Login lewat HTTP dan mengembalikan isi header `Cookie` (`sesi=...`).
pub async fn login(app: &Router, username: &str) -> String {
    let body = format!("username={username}&password={PASSWORD_TES}");
    let respons = kirim(app, post_form("/login", &body, None)).await;
    assert_eq!(
        respons.status,
        StatusCode::SEE_OTHER,
        "login {username} gagal"
    );
    let set_cookie = respons.header("set-cookie").expect("tidak ada set-cookie");
    // "sesi=abc...; HttpOnly; ..." -> "sesi=abc..."
    set_cookie.split(';').next().unwrap().to_string()
}

/// Membuat akun lalu login, mengembalikan (id, cookie).
pub async fn masuk_sebagai(
    db: &PgPool,
    app: &Router,
    username: &str,
    peran: Peran,
) -> (i64, String) {
    let id = buat_pengguna(db, username, peran).await;
    let cookie = login(app, username).await;
    (id, cookie)
}
