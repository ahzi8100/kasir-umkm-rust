//! Ganti password sendiri.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use crate::auth::token_dari_cookie;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, render};

#[derive(Template)]
#[template(path = "akun/password.html")]
struct HalamanPassword {
    layout: Layout,
    error: ErrorForm,
}

/// `GET /akun/password`
pub async fn halaman_password(
    pengguna: PenggunaLogin,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    render(&HalamanPassword {
        layout: Layout::baru("Ganti password", "akun", &pengguna)
            .dengan_pesan(param.pesan.as_deref()),
        error: ErrorForm::default(),
    })
}

#[derive(Deserialize)]
pub struct PasswordForm {
    password_lama: String,
    password_baru: String,
    ulangi_password: String,
}

impl PasswordForm {
    /// Memeriksa isian form; hasilnya password baru yang sah.
    fn validasi(&self) -> Result<String, Vec<ErrorField>> {
        let mut error = Vec::new();
        if self.password_lama.is_empty() {
            error.push(ErrorField::baru("password_lama", "Wajib diisi"));
        }
        let baru = validasi::password(&self.password_baru)
            .map_err(|pesan| error.push(ErrorField::baru("password_baru", pesan)))
            .ok();
        if self.ulangi_password != self.password_baru {
            error.push(ErrorField::baru(
                "ulangi_password",
                "Tidak sama dengan password baru",
            ));
        }
        match baru {
            Some(baru) if error.is_empty() => Ok(baru),
            _ => Err(error),
        }
    }
}

/// `POST /akun/password`
pub async fn ganti_password(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    jar: CookieJar,
    Form(form): Form<PasswordForm>,
) -> Result<Response, AppError> {
    let tampilkan_error = |error: Vec<ErrorField>| -> Result<Response, AppError> {
        let html = render(&HalamanPassword {
            layout: Layout::baru("Ganti password", "akun", &pengguna),
            error: ErrorForm(error),
        })?;
        Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
    };

    let password_baru = match form.validasi() {
        Ok(baru) => baru,
        Err(error) => return tampilkan_error(error),
    };
    let token = token_dari_cookie(&jar).ok_or(AppError::BelumLogin)?;

    match services::auth::ganti_password(
        &state.db,
        pengguna.id,
        &form.password_lama,
        &password_baru,
        &token,
    )
    .await
    {
        Ok(()) => Ok(Redirect::to("/akun/password?pesan=password-diganti").into_response()),
        Err(AppError::Validasi(pesan)) => {
            tampilkan_error(vec![ErrorField::baru("password_lama", pesan)])
        }
        Err(error) => Err(error),
    }
}
