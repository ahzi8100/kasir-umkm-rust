//! Beranda dan pemeriksaan kesehatan aplikasi.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};

use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;

/// `GET /`: pemilik diarahkan ke dasbor, kasir ke layar kasir.
/// Tamu otomatis diarahkan ke `/login` oleh extractor `PenggunaLogin`.
pub async fn index(pengguna: PenggunaLogin) -> Redirect {
    if pengguna.adalah_pemilik() {
        Redirect::to("/dasbor")
    } else {
        Redirect::to("/kasir")
    }
}

/// `GET /health`: `OK` jika database bisa dihubungi, 503 jika tidak.
pub async fn health(State(state): State<AppState>) -> Response {
    match services::cek_database(&state.db).await {
        Ok(()) => (StatusCode::OK, "OK").into_response(),
        Err(error) => {
            tracing::warn!(%error, "health check gagal");
            (StatusCode::SERVICE_UNAVAILABLE, "DATABASE TIDAK TERSEDIA").into_response()
        }
    }
}
