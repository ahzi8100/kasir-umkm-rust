//! Kelola akun pengguna (khusus pemilik).

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::{Pengguna, PenggunaLogin, Peran};
use crate::services;
use crate::services::pengguna::PenggunaBaru;
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, ParamPesan, adalah_htmx, render};

#[derive(Template)]
#[template(path = "pengguna/daftar.html")]
struct HalamanDaftarPengguna {
    layout: Layout,
    pengguna: Vec<Pengguna>,
    pengguna_login_id: i64,
}

/// Satu baris tabel pengguna, dipakai ulang oleh respons htmx.
/// Nama field-nya sama dengan variabel yang dipakai `_baris.html`.
#[derive(Template)]
#[template(path = "pengguna/_baris.html")]
struct BarisPengguna {
    p: Pengguna,
    pengguna_login_id: i64,
}

#[derive(Template)]
#[template(path = "pengguna/form.html")]
struct HalamanFormPengguna {
    layout: Layout,
    form: PenggunaForm,
    error: ErrorForm,
}

async fn halaman_daftar(
    state: &AppState,
    pemilik: &PenggunaLogin,
    layout: Layout,
) -> Result<HalamanDaftarPengguna, AppError> {
    Ok(HalamanDaftarPengguna {
        layout,
        pengguna: services::pengguna::daftar(&state.db).await?,
        pengguna_login_id: pemilik.id,
    })
}

/// `GET /pengguna`
pub async fn daftar(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    let layout =
        Layout::baru("Pengguna", "pengguna", &pemilik).dengan_pesan(param.pesan.as_deref());
    render(&halaman_daftar(&state, &pemilik, layout).await?)
}

/// Isian form tambah pengguna, apa adanya dari browser.
#[derive(Debug, Default, Deserialize)]
pub struct PenggunaForm {
    username: String,
    nama: String,
    password: String,
    peran: String,
}

impl PenggunaForm {
    fn validasi(&self) -> Result<PenggunaBaru, Vec<ErrorField>> {
        let mut error = Vec::new();
        // `.map_err(...).ok()` mencatat error ke daftar lalu mengubah hasilnya
        // menjadi `Option`, sehingga semua field tetap diperiksa dan pengguna
        // melihat semua kesalahan sekaligus.
        let username = validasi::username(&self.username)
            .map_err(|p| error.push(ErrorField::baru("username", p)))
            .ok();
        let nama = validasi::teks_wajib(&self.nama, 100)
            .map_err(|p| error.push(ErrorField::baru("nama", p)))
            .ok();
        let password = validasi::password(&self.password)
            .map_err(|p| error.push(ErrorField::baru("password", p)))
            .ok();
        let peran = self
            .peran
            .parse::<Peran>()
            .map_err(|_| error.push(ErrorField::baru("peran", "Pilih peran")))
            .ok();

        match (username, nama, password, peran) {
            (Some(username), Some(nama), Some(password), Some(peran)) => Ok(PenggunaBaru {
                username,
                nama,
                password,
                peran,
            }),
            _ => Err(error),
        }
    }
}

/// `GET /pengguna/baru`
pub async fn form_baru(Pemilik(pemilik): Pemilik) -> Result<impl IntoResponse, AppError> {
    render(&HalamanFormPengguna {
        layout: Layout::baru("Tambah pengguna", "pengguna", &pemilik),
        form: PenggunaForm {
            peran: "kasir".to_string(),
            ..PenggunaForm::default()
        },
        error: ErrorForm::default(),
    })
}

/// `POST /pengguna`
pub async fn buat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<PenggunaForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok(data) => match services::pengguna::buat(&state.db, data).await {
            Ok(_) => return Ok(Redirect::to("/pengguna?pesan=pengguna-dibuat").into_response()),
            // Satu-satunya constraint UNIQUE di tabel ini adalah username.
            Err(AppError::Konflik(pesan)) => vec![ErrorField::baru("username", pesan)],
            Err(e) => return Err(e),
        },
        Err(error) => error,
    };

    // Password tidak dikembalikan ke form demi keamanan.
    let form = PenggunaForm {
        password: String::new(),
        ..form
    };
    let html = render(&HalamanFormPengguna {
        layout: Layout::baru("Tambah pengguna", "pengguna", &pemilik),
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

#[derive(Deserialize)]
pub struct AktifForm {
    /// `true` untuk mengaktifkan, `false` untuk menonaktifkan.
    aktif: String,
}

/// `POST /pengguna/{id}/aktif`: htmx menerima baris baru, form biasa diarahkan ulang.
pub async fn atur_aktif(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<AktifForm>,
) -> Result<Response, AppError> {
    let aktif = form.aktif == "true";
    let pengguna = services::pengguna::atur_aktif(&state.db, pemilik.id, id, aktif).await?;

    if adalah_htmx(&headers) {
        Ok(render(&BarisPengguna {
            p: pengguna,
            pengguna_login_id: pemilik.id,
        })?
        .into_response())
    } else {
        Ok(Redirect::to("/pengguna?pesan=status-pengguna").into_response())
    }
}

#[derive(Deserialize)]
pub struct ResetPasswordForm {
    password_baru: String,
}

/// `POST /pengguna/{id}/reset-password`
pub async fn reset_password(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    Form(form): Form<ResetPasswordForm>,
) -> Result<Response, AppError> {
    match validasi::password(&form.password_baru) {
        Ok(password) => {
            services::pengguna::reset_password(&state.db, id, &password).await?;
            Ok(Redirect::to("/pengguna?pesan=password-direset").into_response())
        }
        Err(_) => {
            let layout = Layout::baru("Pengguna", "pengguna", &pemilik)
                .dengan_pesan_gagal("Password baru harus 8–128 karakter; password belum diubah.");
            let html = render(&halaman_daftar(&state, &pemilik, layout).await?)?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
        }
    }
}
