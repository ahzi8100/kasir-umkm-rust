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
use kasir_umkm::services::produk::{self, DataProduk};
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

/// Data produk sederhana untuk tes.
pub fn data_produk(nama: &str, harga_jual: i64) -> DataProduk {
    DataProduk {
        kategori_id: None,
        barcode: None,
        nama: nama.to_string(),
        satuan: "pcs".to_string(),
        harga_jual,
        harga_beli: harga_jual * 8 / 10,
        stok_minimum: 0,
    }
}

/// Membuat produk dengan stok awal tertentu, mengembalikan id-nya.
pub async fn buat_produk(
    db: &PgPool,
    nama: &str,
    harga_jual: i64,
    stok: i32,
    pengguna_id: i64,
) -> i64 {
    produk::buat(db, &data_produk(nama, harga_jual), stok, pengguna_id)
        .await
        .unwrap()
}

/// Stok produk saat ini langsung dari database.
pub async fn stok_produk(db: &PgPool, produk_id: i64) -> i32 {
    sqlx::query_scalar("SELECT stok FROM produk WHERE id = $1")
        .bind(produk_id)
        .fetch_one(db)
        .await
        .unwrap()
}

/// Jumlah seluruh mutasi stok sebuah produk (harus sama dengan stoknya).
pub async fn total_mutasi(db: &PgPool, produk_id: i64) -> i64 {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(jumlah), 0)::BIGINT FROM mutasi_stok WHERE produk_id = $1",
    )
    .bind(produk_id)
    .fetch_one(db)
    .await
    .unwrap()
}

/// Menambah produk ke keranjang kasir lewat service.
pub async fn isi_keranjang(db: &PgPool, kasir_id: i64, produk_id: i64, jumlah: i32) {
    kasir_umkm::services::keranjang::tambah(db, kasir_id, produk_id, jumlah)
        .await
        .unwrap();
}

/// Waktu tetap untuk tes: 3 Des 2026 17.30 UTC = 4 Des 2026 00.30 WIB.
pub fn waktu_tes() -> chrono::DateTime<chrono::Utc> {
    use chrono::TimeZone;
    chrono::Utc
        .with_ymd_and_hms(2026, 12, 3, 17, 30, 0)
        .unwrap()
}

/// Isian pembayaran tunai tanpa diskon.
pub fn bayar_tunai(dibayar: i64) -> kasir_umkm::services::transaksi::InputBayar {
    kasir_umkm::services::transaksi::InputBayar {
        diskon: 0,
        metode_bayar: kasir_umkm::models::transaksi::MetodeBayar::Tunai,
        dibayar: Some(dibayar),
    }
}

/// Jumlah baris di sebuah tabel (nama tabel ditulis tetap di tes, bukan input).
pub async fn hitung_baris(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

/// Waktu UTC untuk jam dinding WIB (UTC+7) tertentu.
pub fn wib(
    tahun: i32,
    bulan: u32,
    hari: u32,
    jam: u32,
    menit: u32,
) -> chrono::DateTime<chrono::Utc> {
    use chrono::TimeZone;
    chrono_tz::Asia::Jakarta
        .with_ymd_and_hms(tahun, bulan, hari, jam, menit, 0)
        .unwrap()
        .with_timezone(&chrono::Utc)
}

/// Membuat transaksi lewat keranjang dan `bayar`, pada waktu tertentu.
pub async fn buat_transaksi(
    db: &PgPool,
    kasir_id: i64,
    item: &[(i64, i32)],
    input: kasir_umkm::services::transaksi::InputBayar,
    sekarang: chrono::DateTime<chrono::Utc>,
) -> i64 {
    for &(produk_id, jumlah) in item {
        isi_keranjang(db, kasir_id, produk_id, jumlah).await;
    }
    kasir_umkm::services::transaksi::bayar(db, kasir_id, &input, sekarang, chrono_tz::Asia::Jakarta)
        .await
        .unwrap()
}

/// `PenggunaLogin` untuk memanggil service secara langsung di tes.
pub fn sebagai(id: i64, peran: Peran) -> kasir_umkm::models::pengguna::PenggunaLogin {
    kasir_umkm::models::pengguna::PenggunaLogin {
        id,
        username: format!("pengguna{id}"),
        nama: format!("Pengguna {id}"),
        peran,
    }
}
