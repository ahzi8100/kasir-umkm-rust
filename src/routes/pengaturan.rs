//! Pengaturan toko (khusus pemilik): identitas toko dan lebar struk.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;
use crate::services;
use crate::services::pengaturan::DataPengaturan;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, render};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PengaturanForm {
    nama_toko: String,
    alamat: String,
    telepon: String,
    catatan_struk: String,
    lebar_struk_mm: String,
}

impl PengaturanForm {
    fn dari_pengaturan(p: &PengaturanToko) -> PengaturanForm {
        PengaturanForm {
            nama_toko: p.nama_toko.clone(),
            alamat: p.alamat.clone(),
            telepon: p.telepon.clone(),
            catatan_struk: p.catatan_struk.clone(),
            lebar_struk_mm: p.lebar_struk_mm.to_string(),
        }
    }

    fn validasi(&self) -> Result<DataPengaturan, Vec<ErrorField>> {
        let mut error = Vec::new();
        let nama_toko = validasi::teks_wajib(&self.nama_toko, 100)
            .map_err(|p| error.push(ErrorField::baru("nama_toko", p)))
            .ok();
        let alamat = validasi::teks_opsional(&self.alamat, 200)
            .map_err(|p| error.push(ErrorField::baru("alamat", p)))
            .ok();
        let telepon = validasi::teks_opsional(&self.telepon, 30)
            .map_err(|p| error.push(ErrorField::baru("telepon", p)))
            .ok();
        let catatan_struk = validasi::teks_opsional(&self.catatan_struk, 200)
            .map_err(|p| error.push(ErrorField::baru("catatan_struk", p)))
            .ok();
        let lebar_struk_mm = match self.lebar_struk_mm.trim() {
            "58" => Some(58),
            "80" => Some(80),
            _ => {
                error.push(ErrorField::baru("lebar_struk_mm", "Pilih 58 mm atau 80 mm"));
                None
            }
        };

        match (nama_toko, alamat, telepon, catatan_struk, lebar_struk_mm) {
            (Some(nama_toko), Some(alamat), Some(telepon), Some(catatan_struk), Some(lebar)) => {
                Ok(DataPengaturan {
                    nama_toko,
                    alamat,
                    telepon,
                    catatan_struk,
                    lebar_struk_mm: lebar,
                })
            }
            _ => Err(error),
        }
    }
}

#[derive(Template)]
#[template(path = "pengaturan/form.html")]
struct HalamanPengaturan {
    layout: Layout,
    form: PengaturanForm,
    error: ErrorForm,
}

/// `GET /pengaturan`
pub async fn form(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    render(&HalamanPengaturan {
        layout: Layout::baru("Pengaturan toko", "pengaturan", &pemilik)
            .dengan_pesan(param.pesan.as_deref()),
        form: PengaturanForm::dari_pengaturan(&pengaturan),
        error: ErrorForm::default(),
    })
}

/// `POST /pengaturan`
pub async fn simpan(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<PengaturanForm>,
) -> Result<Response, AppError> {
    match form.validasi() {
        Ok(data) => {
            services::pengaturan::simpan(&state.db, &data).await?;
            Ok(Redirect::to("/pengaturan?pesan=pengaturan-disimpan").into_response())
        }
        Err(error) => {
            let html = render(&HalamanPengaturan {
                layout: Layout::baru("Pengaturan toko", "pengaturan", &pemilik),
                form,
                error: ErrorForm(error),
            })?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
        }
    }
}
