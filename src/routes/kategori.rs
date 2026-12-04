//! Kelola kategori produk (khusus pemilik).

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::Kategori;
use crate::services;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, arahkan, render};

#[derive(Template)]
#[template(path = "kategori/daftar.html")]
struct HalamanKategori {
    layout: Layout,
    kategori: Vec<Kategori>,
    nama_baru: String,
    error: ErrorForm,
}

async fn halaman(
    state: &AppState,
    pemilik: &PenggunaLogin,
    pesan: Option<&str>,
) -> Result<HalamanKategori, AppError> {
    Ok(HalamanKategori {
        layout: Layout::baru("Kategori", "produk", pemilik).dengan_pesan(pesan),
        kategori: services::produk::daftar_kategori(&state.db).await?,
        nama_baru: String::new(),
        error: ErrorForm::default(),
    })
}

/// `GET /kategori`
pub async fn daftar(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    render(&halaman(&state, &pemilik, param.pesan.as_deref()).await?)
}

#[derive(Deserialize)]
pub struct KategoriForm {
    nama: String,
}

/// `POST /kategori`: tambah kategori.
pub async fn buat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<KategoriForm>,
) -> Result<Response, AppError> {
    let pesan_error = match validasi::teks_wajib(&form.nama, 50) {
        Ok(nama) => match services::produk::buat_kategori(&state.db, &nama).await {
            Ok(_) => return Ok(Redirect::to("/kategori?pesan=kategori-dibuat").into_response()),
            Err(AppError::Konflik(pesan)) => pesan,
            Err(e) => return Err(e),
        },
        Err(pesan) => pesan,
    };

    let mut halaman = halaman(&state, &pemilik, None).await?;
    halaman.nama_baru = form.nama;
    halaman.error = ErrorForm(vec![ErrorField::baru("nama", pesan_error)]);
    Ok((StatusCode::UNPROCESSABLE_ENTITY, render(&halaman)?).into_response())
}

/// `POST /kategori/{id}`: ganti nama kategori.
pub async fn ganti_nama(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    Form(form): Form<KategoriForm>,
) -> Result<Response, AppError> {
    let pesan_error = match validasi::teks_wajib(&form.nama, 50) {
        Ok(nama) => match services::produk::ganti_nama_kategori(&state.db, id, &nama).await {
            Ok(()) => return Ok(Redirect::to("/kategori?pesan=kategori-diubah").into_response()),
            Err(AppError::Konflik(pesan)) => pesan,
            Err(e) => return Err(e),
        },
        Err(pesan) => pesan,
    };

    let mut halaman = halaman(&state, &pemilik, None).await?;
    halaman.layout = halaman
        .layout
        .dengan_pesan_gagal(format!("Nama kategori belum diganti: {pesan_error}"));
    Ok((StatusCode::UNPROCESSABLE_ENTITY, render(&halaman)?).into_response())
}

/// `POST /kategori/{id}/hapus`: produk di dalamnya menjadi tanpa kategori.
pub async fn hapus(
    State(state): State<AppState>,
    Pemilik(_pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    services::produk::hapus_kategori(&state.db, id).await?;
    Ok(arahkan(&headers, "/kategori?pesan=kategori-dihapus"))
}
