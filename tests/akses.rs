//! Tes Tahap 7: matriks hak akses.
//!
//! Setiap rute di bagian 9 dokumen perancangan dicoba sebagai tamu, kasir, dan
//! pemilik. Ini tes berbasis tabel: datanya satu daftar `Rute`, dan satu
//! perulangan memeriksa semuanya. Menambah rute baru cukup dengan menambah satu
//! baris di `daftar_rute`.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use common::*;
use kasir_umkm::auth::NAMA_COOKIE_SESI;
use kasir_umkm::models::pengguna::Peran;
use kasir_umkm::services;
use sqlx::PgPool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Akses {
    Publik,
    /// Pemilik dan kasir.
    Semua,
    Pemilik,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sebagai {
    Tamu,
    Kasir,
    Pemilik,
}

/// Hasil yang dilihat dari luar.
#[derive(Debug, PartialEq, Eq)]
enum Hasil {
    /// 303 ke `/login` tanpa Set-Cookie: extractor menolak karena belum login.
    KeLogin,
    /// 403: login, tetapi perannya tidak boleh.
    Ditolak,
    /// Handler benar-benar berjalan (berhasil atau gagal validasi).
    Diizinkan,
}

struct Rute {
    metode: &'static str,
    path: String,
    body: String,
    akses: Akses,
}

fn get_(path: impl Into<String>, akses: Akses) -> Rute {
    Rute {
        metode: "GET",
        path: path.into(),
        body: String::new(),
        akses,
    }
}

fn post_(path: impl Into<String>, body: impl Into<String>, akses: Akses) -> Rute {
    Rute {
        metode: "POST",
        path: path.into(),
        body: body.into(),
        akses,
    }
}

/// Id data contoh yang dipakai di path.
struct Data {
    kasir: i64,
    pemilik: i64,
    pengguna_lain: i64,
    produk: i64,
    kategori: i64,
    /// Transaksi milik `kasir`, sehingga kasir boleh membukanya.
    transaksi: i64,
}

async fn siapkan(db: &PgPool) -> Data {
    let pemilik = buat_pengguna(db, "pemilik", Peran::Pemilik).await;
    let kasir = buat_pengguna(db, "kasir1", Peran::Kasir).await;
    let pengguna_lain = buat_pengguna(db, "kasir2", Peran::Kasir).await;
    let kategori = services::produk::buat_kategori(db, "Minuman")
        .await
        .unwrap();
    let produk = buat_produk(db, "Teh botol", 5_000, 100, pemilik).await;
    let transaksi =
        buat_transaksi(db, kasir, &[(produk, 1)], bayar_tunai(5_000), waktu_tes()).await;
    Data {
        kasir,
        pemilik,
        pengguna_lain,
        produk,
        kategori,
        transaksi,
    }
}

/// Semua rute bagian 9, berurutan menurut tahap. Rute yang mengubah data
/// diletakkan setelah rute yang masih memerlukan data itu.
fn daftar_rute(d: &Data) -> Vec<Rute> {
    use Akses::*;
    let p = d.produk;
    let k = d.kategori;
    let u = d.pengguna_lain;
    let t = d.transaksi;
    vec![
        // Tahap 1
        get_("/health", Publik),
        get_("/static/app.css", Publik),
        // Tahap 2
        get_("/login", Publik),
        post_("/login", "username=tidakada&password=salah", Publik),
        get_("/", Semua),
        get_("/akun/password", Semua),
        post_("/akun/password", "", Semua),
        get_("/pengguna", Pemilik),
        get_("/pengguna/baru", Pemilik),
        post_("/pengguna", "", Pemilik),
        post_(format!("/pengguna/{u}/aktif"), "aktif=true", Pemilik),
        post_(format!("/pengguna/{u}/reset-password"), "", Pemilik),
        // Tahap 3
        get_("/produk", Semua),
        get_("/produk?q=teh&status=aktif&hal=1", Semua),
        get_("/produk/baru", Pemilik),
        post_("/produk", "", Pemilik),
        get_(format!("/produk/{p}/ubah"), Pemilik),
        post_(format!("/produk/{p}"), "", Pemilik),
        post_(format!("/produk/{p}/aktif"), "aktif=true", Pemilik),
        get_("/kategori", Pemilik),
        post_("/kategori", "", Pemilik),
        post_(format!("/kategori/{k}"), "", Pemilik),
        // Tahap 4
        get_("/stok/masuk", Semua),
        post_("/stok/masuk", "", Semua),
        get_("/stok/penyesuaian", Pemilik),
        post_("/stok/penyesuaian", "", Pemilik),
        get_("/stok/mutasi", Pemilik),
        get_("/stok/menipis", Semua),
        // Tahap 5
        get_("/kasir", Semua),
        get_("/kasir/cari?q=teh", Semua),
        post_("/kasir/scan", "q=teh", Semua),
        post_("/kasir/keranjang", format!("produk_id={p}&jumlah=1"), Semua),
        post_(format!("/kasir/keranjang/{p}"), "jumlah=2", Semua),
        post_(
            "/kasir/ringkasan",
            "diskon=0&metode_bayar=tunai&dibayar=",
            Semua,
        ),
        post_("/kasir/kosongkan", "", Semua),
        post_(
            "/kasir/bayar",
            "diskon=0&metode_bayar=tunai&dibayar=0",
            Semua,
        ),
        get_(format!("/transaksi/{t}/struk"), Semua),
        get_("/pengaturan", Pemilik),
        post_("/pengaturan", "", Pemilik),
        // Tahap 6
        get_("/transaksi", Semua),
        get_(format!("/transaksi/{t}"), Semua),
        get_("/dasbor", Pemilik),
        get_("/laporan/penjualan", Pemilik),
        get_("/laporan/penjualan.csv", Pemilik),
        // Rute yang menghapus atau membatalkan data diletakkan di akhir.
        post_(format!("/transaksi/{t}/batal"), "alasan=Uji+akses", Pemilik),
        post_(format!("/kategori/{k}/hapus"), "", Pemilik),
        post_("/logout", "", Semua),
    ]
}

/// Sesi baru langsung lewat service, tanpa argon2, agar tes cepat. Setiap
/// request memakai sesi baru, sehingga `/logout` tidak memengaruhi baris lain.
async fn cookie_untuk(db: &PgPool, pengguna_id: i64) -> String {
    let token = services::auth::buat_sesi(db, pengguna_id, Utc::now(), 1)
        .await
        .unwrap();
    format!("{NAMA_COOKIE_SESI}={token}")
}

fn request(rute: &Rute, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(rute.metode).uri(&rute.path);
    if rute.metode == "POST" {
        builder = builder.header("content-type", "application/x-www-form-urlencoded");
    }
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    builder.body(Body::from(rute.body.clone())).unwrap()
}

fn golongkan(respons: &Respons) -> Hasil {
    let ke_login = respons.status == StatusCode::SEE_OTHER
        && respons.header("location") == Some("/login")
        && respons.header("set-cookie").is_none();
    if ke_login {
        Hasil::KeLogin
    } else if respons.status == StatusCode::FORBIDDEN {
        Hasil::Ditolak
    } else {
        Hasil::Diizinkan
    }
}

fn harapan(akses: Akses, sebagai: Sebagai) -> Hasil {
    match (akses, sebagai) {
        (Akses::Publik, _) => Hasil::Diizinkan,
        (_, Sebagai::Tamu) => Hasil::KeLogin,
        (Akses::Pemilik, Sebagai::Kasir) => Hasil::Ditolak,
        _ => Hasil::Diizinkan,
    }
}

#[sqlx::test]
async fn matriks_hak_akses_semua_rute(db: PgPool) {
    let d = siapkan(&db).await;
    let app = app_tes(db.clone());
    let rute = daftar_rute(&d);
    let mut gagal = Vec::new();

    // Kasir lebih dulu: pemilik membatalkan transaksi dan menghapus kategori.
    for sebagai in [Sebagai::Tamu, Sebagai::Kasir, Sebagai::Pemilik] {
        for r in &rute {
            let cookie = match sebagai {
                Sebagai::Tamu => None,
                Sebagai::Kasir => Some(cookie_untuk(&db, d.kasir).await),
                Sebagai::Pemilik => Some(cookie_untuk(&db, d.pemilik).await),
            };
            let respons = kirim(&app, request(r, cookie.as_deref())).await;
            let hasil = golongkan(&respons);
            let diharapkan = harapan(r.akses, sebagai);

            // "Diizinkan" juga berarti rutenya ada, datanya ditemukan, dan tidak
            // terjadi error server.
            let status_aneh = matches!(
                respons.status,
                StatusCode::NOT_FOUND
                    | StatusCode::METHOD_NOT_ALLOWED
                    | StatusCode::INTERNAL_SERVER_ERROR
            );
            if hasil != diharapkan || (hasil == Hasil::Diizinkan && status_aneh) {
                gagal.push(format!(
                    "{:?} {} {}: diharapkan {:?}, didapat {:?} (status {})",
                    sebagai, r.metode, r.path, diharapkan, hasil, respons.status
                ));
            }
        }
    }
    assert!(gagal.is_empty(), "\n{}", gagal.join("\n"));
}

#[sqlx::test]
async fn tamu_htmx_diarahkan_lewat_hx_redirect(db: PgPool) {
    let app = app_tes(db);
    for uri in ["/kasir/ringkasan", "/kasir/keranjang", "/transaksi/1/batal"] {
        let respons = kirim(&app, htmx(post_form(uri, "", None))).await;
        assert_eq!(respons.status, StatusCode::OK, "{uri}");
        assert_eq!(respons.header("hx-redirect"), Some("/login"), "{uri}");
    }
}
