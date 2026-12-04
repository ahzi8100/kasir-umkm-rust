//! Halaman login, proses login, dan logout.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use chrono::Utc;
use serde::Deserialize;

use crate::auth::{cookie_hapus_sesi, cookie_sesi, token_dari_cookie};
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::services;
use crate::services::batas_login::PESAN_TERBLOKIR;
use crate::state::AppState;
use crate::views::{Layout, ParamPesan, render};

#[derive(Template)]
#[template(path = "auth/login.html")]
struct HalamanLogin {
    layout: Layout,
    username: String,
    error: Option<String>,
}

/// `GET /login`
pub async fn halaman_login(Query(param): Query<ParamPesan>) -> Result<impl IntoResponse, AppError> {
    render(&HalamanLogin {
        layout: Layout::tamu("Masuk").dengan_pesan(param.pesan.as_deref()),
        username: String::new(),
        error: None,
    })
}

#[derive(Deserialize)]
pub struct LoginForm {
    username: String,
    password: String,
}

/// `POST /login`
pub async fn proses_login(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let sekarang = Utc::now();

    // Username yang sudah 5 kali mencoba tanpa berhasil dalam 15 menit ditolak
    // sebelum password diperiksa, termasuk jika kali ini password-nya benar.
    if !state.batas_login.izinkan(&form.username, sekarang) {
        tracing::warn!(username = %form.username.trim(), "login diblokir sementara");
        let html = render(&HalamanLogin {
            layout: Layout::tamu("Masuk"),
            username: form.username,
            error: Some(PESAN_TERBLOKIR.to_string()),
        })?;
        return Ok((StatusCode::TOO_MANY_REQUESTS, html).into_response());
    }

    let hasil = services::auth::login(
        &state.db,
        &form.username,
        &form.password,
        sekarang,
        state.config.lama_sesi_jam,
    )
    .await;

    match hasil {
        Ok(sesi) => {
            state.batas_login.reset(&form.username);
            tracing::info!(username = %sesi.pengguna.username, "login berhasil");
            let jar = jar.add(cookie_sesi(sesi.token, state.config.cookie_secure));
            Ok((jar, Redirect::to("/")).into_response())
        }
        Err(AppError::Validasi(pesan)) => {
            // Percobaan ini sudah tercatat oleh `izinkan` di atas.
            // Password tidak pernah ditulis ke log; username boleh.
            tracing::warn!(username = %form.username.trim(), "login gagal");
            let html = render(&HalamanLogin {
                layout: Layout::tamu("Masuk"),
                username: form.username,
                error: Some(pesan),
            })?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
        }
        Err(error) => Err(error),
    }
}

/// `POST /logout`: hapus sesi di database dan cookie di browser.
pub async fn logout(
    State(state): State<AppState>,
    _pengguna: PenggunaLogin,
    jar: CookieJar,
) -> Result<impl IntoResponse, AppError> {
    if let Some(token) = token_dari_cookie(&jar) {
        services::auth::logout(&state.db, &token).await?;
    }
    Ok((
        jar.remove(cookie_hapus_sesi()),
        Redirect::to("/login?pesan=keluar"),
    ))
}
