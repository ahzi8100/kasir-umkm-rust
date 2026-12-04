//! Layar kasir (sementara; dibangun lengkap di Tahap 5).

use askama::Template;
use axum::response::IntoResponse;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::views::{Layout, render};

#[derive(Template)]
#[template(path = "kasir/layar.html")]
struct HalamanKasir {
    layout: Layout,
}

/// `GET /kasir`
pub async fn layar(pengguna: PenggunaLogin) -> Result<impl IntoResponse, AppError> {
    render(&HalamanKasir {
        layout: Layout::baru("Kasir", "kasir", &pengguna),
    })
}
