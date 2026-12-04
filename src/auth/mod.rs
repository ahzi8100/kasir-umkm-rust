//! Autentikasi di sisi HTTP: extractor `PenggunaLogin` dan `Pemilik`, serta
//! middleware cek header `Origin`.
//!
//! Logika password dan sesi ada di `services/auth.rs`; modul ini hanya
//! menghubungkannya dengan request axum.

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::Utc;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;

/// Nama cookie sesi.
pub const NAMA_COOKIE_SESI: &str = "sesi";

/// Membuat cookie sesi dengan flag keamanan yang benar.
///
/// - `HttpOnly`: JavaScript tidak bisa membaca cookie, jadi XSS tidak bisa mencurinya.
/// - `SameSite=Lax`: cookie tidak ikut terkirim pada POST dari situs lain.
/// - `Secure`: hanya dikirim lewat HTTPS (diaktifkan di produksi).
///
/// Cookie tidak diberi `Max-Age`, jadi hilang saat browser ditutup. Masa
/// berlaku sesi yang sebenarnya dijaga di database (`kedaluwarsa_pada`).
pub fn cookie_sesi(token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((NAMA_COOKIE_SESI, token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .path("/")
        .secure(secure)
        .build()
}

/// Cookie kosong untuk menghapus cookie sesi di browser.
pub fn cookie_hapus_sesi() -> Cookie<'static> {
    Cookie::build((NAMA_COOKIE_SESI, "")).path("/").build()
}

/// Token sesi mentah dari cookie request, jika ada.
pub fn token_dari_cookie(jar: &CookieJar) -> Option<String> {
    jar.get(NAMA_COOKIE_SESI).map(|c| c.value().to_string())
}

/// Extractor: handler yang menerima `PenggunaLogin` hanya berjalan jika
/// request membawa cookie sesi yang sah. Jika tidak, hasilnya
/// `AppError::BelumLogin`, yang diarahkan ke halaman login.
///
/// Sejak axum 0.8, trait ini cukup diimplementasikan dengan `async fn` biasa
/// tanpa makro `#[async_trait]`.
impl FromRequestParts<AppState> for PenggunaLogin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Jika extractor ini sudah berjalan untuk request yang sama
        // (misalnya lewat `Pemilik`), pakai hasilnya agar tidak query dua kali.
        if let Some(pengguna) = parts.extensions.get::<PenggunaLogin>() {
            return Ok(pengguna.clone());
        }

        let jar = CookieJar::from_headers(&parts.headers);
        let token = token_dari_cookie(&jar).ok_or(AppError::BelumLogin)?;
        let pengguna = services::auth::pengguna_dari_token(&state.db, &token, Utc::now())
            .await?
            .ok_or(AppError::BelumLogin)?;

        parts.extensions.insert(pengguna.clone());
        Ok(pengguna)
    }
}

/// Extractor untuk rute khusus pemilik. Kasir mendapat 403 (`Terlarang`).
///
/// Ini *newtype*: struct dengan satu field yang membungkus `PenggunaLogin`,
/// sehingga tipe handler langsung menunjukkan siapa yang boleh memanggilnya.
pub struct Pemilik(pub PenggunaLogin);

impl FromRequestParts<AppState> for Pemilik {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let pengguna = PenggunaLogin::from_request_parts(parts, state).await?;
        if pengguna.adalah_pemilik() {
            Ok(Pemilik(pengguna))
        } else {
            Err(AppError::Terlarang)
        }
    }
}

/// Middleware: tolak request yang mengubah data (selain GET/HEAD) jika
/// membawa header `Origin` yang berbeda dari `BASE_URL`.
///
/// Ini lapisan pertahanan tambahan terhadap CSRF, di samping `SameSite=Lax`.
pub async fn cek_origin(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let metode_aman = matches!(*request.method(), Method::GET | Method::HEAD);
    if !metode_aman
        && let Some(origin) = request.headers().get(header::ORIGIN)
        && origin.as_bytes() != state.config.base_url.as_bytes()
    {
        tracing::warn!(origin = ?origin, "request ditolak: Origin tidak cocok");
        return AppError::Terlarang.into_response();
    }
    next.run(request).await
}
