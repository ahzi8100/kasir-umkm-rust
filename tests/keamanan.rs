//! Tes Tahap 7: header keamanan, pembatas login, batas body, dan halaman error.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::routes::{CSP, MAKS_BODY};
use sqlx::PgPool;

fn cek_header_keamanan(respons: &Respons, konteks: &str) {
    assert_eq!(
        respons.header("content-security-policy"),
        Some(CSP),
        "{konteks}"
    );
    assert_eq!(
        respons.header("x-content-type-options"),
        Some("nosniff"),
        "{konteks}"
    );
    assert_eq!(
        respons.header("referrer-policy"),
        Some("same-origin"),
        "{konteks}"
    );
}

#[test]
fn csp_sesuai_dokumen() {
    assert_eq!(
        CSP,
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; frame-ancestors 'none'; form-action 'self'"
    );
}

#[sqlx::test]
async fn header_keamanan_di_semua_jenis_respons(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let head = Request::builder()
        .method("HEAD")
        .uri("/login")
        .body(Body::empty())
        .unwrap();
    let kasus = [
        ("HEAD /login", kirim(&app, head).await),
        ("halaman login", kirim(&app, get("/login")).await),
        ("file statis", kirim(&app, get("/static/app.js")).await),
        ("redirect tamu", kirim(&app, get("/kasir")).await),
        ("404", kirim(&app, get("/tidak-ada")).await),
        (
            "403",
            kirim(&app, get_dengan("/dasbor", &cookie_kasir)).await,
        ),
        ("health", kirim(&app, get("/health")).await),
    ];
    for (konteks, respons) in &kasus {
        cek_header_keamanan(respons, konteks);
    }
}

#[sqlx::test]
async fn login_diblokir_setelah_lima_kali_gagal(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    buat_pengguna(&db, "kasir2", Peran::Kasir).await;

    for _ in 0..5 {
        let respons = kirim(
            &app,
            post_form("/login", "username=kasir1&password=salah", None),
        )
        .await;
        assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(respons.body.contains("Username atau password salah"));
    }

    // Percobaan ke-6 ditolak, walaupun password-nya benar, dan huruf besar
    // atau spasi pada username tidak mengelabui pembatas.
    let body = format!("username=+Kasir1+&password={PASSWORD_TES}");
    let respons = kirim(&app, post_form("/login", &body, None)).await;
    assert_eq!(respons.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(
        respons
            .body
            .contains("Terlalu banyak percobaan, coba lagi nanti")
    );
    assert!(respons.header("set-cookie").is_none());

    // Username lain tidak ikut terblokir.
    login(&app, "kasir2").await;
}

#[sqlx::test]
async fn login_berhasil_mereset_hitungan_gagal(db: PgPool) {
    let app = app_tes(db.clone());
    buat_pengguna(&db, "kasir1", Peran::Kasir).await;
    for _ in 0..4 {
        kirim(
            &app,
            post_form("/login", "username=kasir1&password=salah", None),
        )
        .await;
    }
    login(&app, "kasir1").await;
    for _ in 0..4 {
        kirim(
            &app,
            post_form("/login", "username=kasir1&password=salah", None),
        )
        .await;
    }
    // Tanpa reset, ini percobaan ke-9 dan akan ditolak.
    login(&app, "kasir1").await;
}

#[sqlx::test]
async fn body_terlalu_besar_ditolak(db: PgPool) {
    let app = app_tes(db.clone());
    let besar = format!("username=a&password={}", "x".repeat(MAKS_BODY));

    // Dengan header Content-Length: ditolak sebelum body dibaca.
    let request = Request::builder()
        .method("POST")
        .uri("/login")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("content-length", besar.len())
        .body(Body::from(besar.clone()))
        .unwrap();
    let respons = kirim(&app, request).await;
    assert_eq!(respons.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(respons.body.contains("Data yang dikirim terlalu besar"));
    assert!(
        respons
            .header("content-type")
            .unwrap()
            .starts_with("text/html")
    );

    // Tanpa Content-Length: body dihentikan saat dibaca melewati batas.
    let respons = kirim(&app, post_form("/login", &besar, None)).await;
    assert_eq!(respons.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(respons.body.contains("Data yang dikirim terlalu besar"));

    // Body normal tetap diterima.
    let respons = kirim(&app, post_form("/login", "username=a&password=b", None)).await;
    assert_eq!(respons.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn penolakan_di_luar_handler_tampil_ramah(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie) = masuk_sebagai(&db, &app, "pemilik", Peran::Pemilik).await;

    // Path yang bukan angka: penolakan extractor `Path`, biasanya teks Inggris.
    let respons = kirim(&app, get_dengan("/transaksi/abc", &cookie)).await;
    assert_eq!(respons.status, StatusCode::BAD_REQUEST);
    assert!(respons.body.contains("Data yang dikirim tidak valid"));
    assert!(respons.body.contains("Kembali ke beranda"));

    // Metode yang salah.
    let respons = kirim(&app, post_form("/dasbor", "", Some(&cookie))).await;
    assert_eq!(respons.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(
        respons
            .body
            .contains("tidak menerima permintaan seperti itu")
    );

    // File statis yang tidak ada.
    let respons = kirim(&app, get("/static/tidak-ada.css")).await;
    assert_eq!(respons.status, StatusCode::NOT_FOUND);
    assert!(respons.body.contains("tidak ditemukan"));

    // Untuk htmx, pesannya teks polos agar app.js bisa menampilkannya.
    let respons = kirim(&app, htmx(get_dengan("/transaksi/abc", &cookie))).await;
    assert_eq!(respons.status, StatusCode::BAD_REQUEST);
    assert_eq!(respons.body, "Data yang dikirim tidak valid.");

    // Halaman login gagal (HTML 422) tidak ikut diubah.
    let respons = kirim(&app, post_form("/login", "username=x&password=y", None)).await;
    assert!(respons.body.contains("Username atau password salah"));
}

#[sqlx::test]
async fn halaman_error_ramah_tanpa_detail_teknis(db: PgPool) {
    let app = app_tes(db.clone());
    let (_, cookie_kasir) = masuk_sebagai(&db, &app, "kasir1", Peran::Kasir).await;

    let respons = kirim(&app, get_dengan("/dasbor", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);
    assert!(respons.body.contains("Akses ditolak"));
    assert!(respons.body.contains("<html"));

    let respons = kirim(&app, get_dengan("/produk/999999/ubah", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::FORBIDDEN);

    let respons = kirim(&app, get_dengan("/transaksi/999999", &cookie_kasir)).await;
    assert_eq!(respons.status, StatusCode::NOT_FOUND);
    assert!(respons.body.contains("Tidak ditemukan"));
}
