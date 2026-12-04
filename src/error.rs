//! Tipe error aplikasi (`AppError`) dan cara mengubahnya menjadi respons HTTP.
//!
//! Handler cukup mengembalikan `Result<_, AppError>` dan memakai `?`.
//! Pengubahan menjadi respons dikerjakan dua langkah:
//!
//! 1. `impl IntoResponse for AppError` membuat respons sederhana dan
//!    menitipkan informasi error di *extensions* respons.
//! 2. Middleware [`tampilkan_error`] membaca titipan itu. Middleware bisa melihat
//!    header request, sehingga tahu apakah request datang dari htmx atau dari
//!    browser biasa, lalu membentuk respons akhir sesuai tabel di bagian 6
//!    dokumen perancangan.

use askama::Template;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::views::{self, Layout};

/// Semua jenis kegagalan yang bisa terjadi saat melayani request.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("belum login")]
    BelumLogin,
    #[error("akses ditolak")]
    Terlarang,
    #[error("data tidak ditemukan")]
    TidakDitemukan,
    /// Input tidak valid; pesannya aman ditampilkan ke pengguna.
    #[error("{0}")]
    Validasi(String),
    /// Aksi bertentangan dengan keadaan data, misalnya stok tidak cukup.
    #[error("{0}")]
    Konflik(String),
    /// `#[from]` membuat `?` otomatis mengubah `sqlx::Error` menjadi `AppError`.
    #[error("error database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("error template: {0}")]
    Template(#[from] askama::Error),
    #[error("error internal: {0}")]
    Internal(String),
}

/// Pesan umum untuk error server. Detail error hanya ditulis ke log.
const PESAN_ERROR_SERVER: &str = "Terjadi kesalahan di server. Silakan coba lagi.";

/// Kelompok error menurut cara menampilkannya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JenisError {
    BelumLogin,
    Terlarang,
    TidakDitemukan,
    Validasi,
    Server,
}

/// Informasi error yang dititipkan di extensions respons untuk middleware.
#[derive(Debug, Clone)]
struct ErrorTertunda {
    jenis: JenisError,
    pesan: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (jenis, pesan) = match self {
            AppError::BelumLogin => (
                JenisError::BelumLogin,
                "Silakan login terlebih dahulu.".to_string(),
            ),
            AppError::Terlarang => (
                JenisError::Terlarang,
                "Anda tidak punya akses ke halaman ini.".to_string(),
            ),
            AppError::TidakDitemukan => (
                JenisError::TidakDitemukan,
                "Halaman atau data yang dicari tidak ditemukan.".to_string(),
            ),
            AppError::Validasi(pesan) | AppError::Konflik(pesan) => (JenisError::Validasi, pesan),
            AppError::Database(error) => {
                tracing::error!(%error, "error database");
                (JenisError::Server, PESAN_ERROR_SERVER.to_string())
            }
            AppError::Template(error) => {
                tracing::error!(%error, "error template");
                (JenisError::Server, PESAN_ERROR_SERVER.to_string())
            }
            AppError::Internal(error) => {
                tracing::error!(%error, "error internal");
                (JenisError::Server, PESAN_ERROR_SERVER.to_string())
            }
        };

        let mut respons = (status_untuk(jenis), pesan.clone()).into_response();
        respons
            .extensions_mut()
            .insert(ErrorTertunda { jenis, pesan });
        respons
    }
}

fn status_untuk(jenis: JenisError) -> StatusCode {
    match jenis {
        JenisError::BelumLogin => StatusCode::SEE_OTHER,
        JenisError::Terlarang => StatusCode::FORBIDDEN,
        JenisError::TidakDitemukan => StatusCode::NOT_FOUND,
        JenisError::Validasi => StatusCode::UNPROCESSABLE_ENTITY,
        JenisError::Server => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Halaman error ramah untuk 403, 404, 422, dan 500.
#[derive(Template)]
#[template(path = "error.html")]
struct HalamanError {
    layout: Layout,
    kode: u16,
    pesan: String,
}

/// Potongan pesan untuk request htmx yang gagal validasi.
#[derive(Template)]
#[template(path = "komponen/pesan_htmx.html")]
struct PesanHtmx {
    pesan: String,
}

/// Middleware yang mengubah `AppError` menjadi respons akhir.
pub async fn tampilkan_error(request: Request, next: Next) -> Response {
    let htmx = views::adalah_htmx(request.headers());
    let respons = next.run(request).await;

    match respons.extensions().get::<ErrorTertunda>().cloned() {
        Some(error) => respons_error(error, htmx),
        None => respons,
    }
}

fn respons_error(error: ErrorTertunda, htmx: bool) -> Response {
    match (error.jenis, htmx) {
        (JenisError::BelumLogin, false) => Redirect::to("/login").into_response(),
        (JenisError::BelumLogin, true) => {
            // htmx tidak mengikuti redirect 303 sebagai pindah halaman,
            // jadi kita minta htmx sendiri yang pindah ke /login.
            let mut respons = StatusCode::OK.into_response();
            respons
                .headers_mut()
                .insert("HX-Redirect", HeaderValue::from_static("/login"));
            respons
        }
        (JenisError::Validasi, true) => {
            // Status 200 karena htmx secara bawaan tidak menukar isi respons 4xx/5xx.
            // Pesan diarahkan ke kotak #pesan-htmx yang ada di setiap halaman.
            let body = PesanHtmx {
                pesan: error.pesan.clone(),
            }
            .render()
            .unwrap_or(error.pesan);
            let mut respons = Html(body).into_response();
            let headers = respons.headers_mut();
            headers.insert("HX-Retarget", HeaderValue::from_static("#pesan-htmx"));
            headers.insert("HX-Reswap", HeaderValue::from_static("innerHTML"));
            respons
        }
        (jenis, true) => {
            // Teks biasa; app.js menampilkannya sebagai notifikasi.
            let mut respons = (status_untuk(jenis), error.pesan).into_response();
            respons.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            );
            respons
        }
        (jenis, false) => {
            let status = status_untuk(jenis);
            let judul = match jenis {
                JenisError::Terlarang => "Akses ditolak",
                JenisError::TidakDitemukan => "Tidak ditemukan",
                JenisError::Validasi => "Permintaan tidak bisa diproses",
                _ => "Terjadi kesalahan",
            };
            let halaman = HalamanError {
                layout: Layout::tamu(judul),
                kode: status.as_u16(),
                pesan: error.pesan.clone(),
            };
            match halaman.render() {
                Ok(html) => (status, Html(html)).into_response(),
                Err(_) => (status, error.pesan).into_response(),
            }
        }
    }
}

/// Handler untuk rute yang tidak terdaftar.
pub async fn tidak_ditemukan() -> AppError {
    AppError::TidakDitemukan
}
