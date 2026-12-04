//! Struk transaksi (Tahap 5); riwayat, detail, dan pembatalan menyusul di Tahap 6.

use askama::Template;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use chrono::DateTime;
use chrono_tz::Tz;

use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;
use crate::models::pengguna::PenggunaLogin;
use crate::models::transaksi::{Transaksi, TransaksiItem};
use crate::services;
use crate::state::AppState;
use crate::util::waktu;
use crate::views::{filters, render};

#[derive(Template)]
#[template(path = "transaksi/struk.html")]
struct HalamanStruk {
    toko: PengaturanToko,
    t: Transaksi,
    item: Vec<TransaksiItem>,
    waktu: DateTime<Tz>,
}

/// `GET /transaksi/{id}/struk`: struk siap cetak.
pub async fn struk(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    // `ambil` sudah memeriksa bahwa kasir hanya membuka transaksinya sendiri.
    let t = services::transaksi::ambil(&state.db, id, &pengguna).await?;
    let item = services::transaksi::item(&state.db, id).await?;
    let toko = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanStruk {
        waktu: waktu::ke_zona_toko(t.dibuat_pada, state.config.zona_waktu),
        toko,
        t,
        item,
    })
}
