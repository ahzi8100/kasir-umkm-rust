//! Beranda dan pemeriksaan kesehatan aplikasi.

use askama::Template;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::error::AppError;
use crate::services;
use crate::state::AppState;
use crate::views::{Layout, render};

/// Beranda sementara: menampilkan nama toko dari database.
#[derive(Template)]
#[template(path = "beranda/index.html")]
struct HalamanBeranda {
    layout: Layout,
    nama_toko: String,
}

/// `GET /`
pub async fn index(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanBeranda {
        layout: Layout::baru("Beranda", "beranda"),
        nama_toko: pengaturan.nama_toko,
    })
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
