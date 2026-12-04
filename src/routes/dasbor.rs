//! Dasbor pemilik (sementara; diganti dasbor lengkap di Tahap 6).

use askama::Template;
use axum::extract::State;
use axum::response::IntoResponse;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::services;
use crate::state::AppState;
use crate::views::{Layout, render};

#[derive(Template)]
#[template(path = "dasbor/index.html")]
struct HalamanDasbor {
    layout: Layout,
    nama_toko: String,
}

/// `GET /dasbor`
pub async fn index(
    State(state): State<AppState>,
    Pemilik(pengguna): Pemilik,
) -> Result<impl IntoResponse, AppError> {
    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanDasbor {
        layout: Layout::baru("Dasbor", "dasbor", &pengguna),
        nama_toko: pengaturan.nama_toko,
    })
}
