//! Barang masuk, stok opname, riwayat mutasi, dan stok menipis.
//!
//! Halaman barang masuk dan stok opname memilih produk lewat pencarian `?q=`,
//! lalu tautan `?produk_id=` membuka form untuk produk itu, tanpa htmx.

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use chrono::DateTime;
use chrono_tz::Tz;
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::Produk;
use crate::models::stok::{JenisMutasi, MutasiStok};
use crate::models::{MAKS_HARGA, MAKS_STOK};
use crate::services;
use crate::services::produk::{FilterKategori, FilterProduk, FilterStatus};
use crate::services::stok::{FilterMutasi, HasilPenyesuaian};
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::util::waktu;
use crate::views::{Layout, Paginasi, filters, nomor_halaman, render};

/// Parameter halaman pemilihan produk: `?q=` untuk mencari, `?produk_id=` untuk memilih.
#[derive(Debug, Default, Deserialize)]
pub struct ParamPilihProduk {
    q: Option<String>,
    produk_id: Option<String>,
    pesan: Option<String>,
}

/// Hasil pencarian produk dan produk yang dipilih (jika ada).
async fn pilih_produk(
    state: &AppState,
    param: &ParamPilihProduk,
) -> Result<(String, Vec<Produk>, Option<Produk>), AppError> {
    let q = param.q.clone().unwrap_or_default();
    let produk = match param.produk_id.as_deref().map(str::parse::<i64>) {
        Some(Ok(id)) => Some(services::produk::ambil(&state.db, id).await?),
        _ => None,
    };
    let hasil = if produk.is_none() && !q.trim().is_empty() {
        let filter = FilterProduk {
            kata: q.clone(),
            kategori: FilterKategori::Semua,
            status: FilterStatus::Semua,
        };
        services::produk::cari(&state.db, &filter, 1).await?.isi
    } else {
        Vec::new()
    };
    Ok((q, hasil, produk))
}

// ---------------------------------------------------------------------------
// Barang masuk (semua peran)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MasukForm {
    produk_id: String,
    jumlah: String,
    harga_beli: String,
    catatan: String,
}

/// Data barang masuk yang sudah divalidasi.
struct DataMasuk {
    produk_id: i64,
    jumlah: i32,
    harga_beli_baru: Option<i64>,
    catatan: String,
}

impl MasukForm {
    fn validasi(&self) -> Result<DataMasuk, Vec<ErrorField>> {
        let mut error = Vec::new();
        let produk_id = self
            .produk_id
            .trim()
            .parse::<i64>()
            .map_err(|_| error.push(ErrorField::baru("produk_id", "Pilih produk")))
            .ok();
        let jumlah = validasi::bilangan(&self.jumlah, 1, MAKS_STOK)
            .map_err(|p| error.push(ErrorField::baru("jumlah", p)))
            .ok();
        let harga_beli_baru = if self.harga_beli.trim().is_empty() {
            Some(None)
        } else {
            validasi::uang(&self.harga_beli, MAKS_HARGA)
                .map(Some)
                .map_err(|p| error.push(ErrorField::baru("harga_beli", p)))
                .ok()
        };
        let catatan = validasi::teks_opsional(&self.catatan, 200)
            .map_err(|p| error.push(ErrorField::baru("catatan", p)))
            .ok();

        match (produk_id, jumlah, harga_beli_baru, catatan) {
            (Some(produk_id), Some(jumlah), Some(harga_beli_baru), Some(catatan)) => {
                Ok(DataMasuk {
                    produk_id,
                    jumlah,
                    harga_beli_baru,
                    catatan,
                })
            }
            _ => Err(error),
        }
    }
}

#[derive(Template)]
#[template(path = "stok/masuk.html")]
struct HalamanMasuk {
    layout: Layout,
    q: String,
    hasil: Vec<Produk>,
    produk: Option<Produk>,
    form: MasukForm,
    error: ErrorForm,
}

/// `GET /stok/masuk?q=&produk_id=`
pub async fn halaman_masuk(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Query(param): Query<ParamPilihProduk>,
) -> Result<impl IntoResponse, AppError> {
    let (q, hasil, produk) = pilih_produk(&state, &param).await?;
    render(&HalamanMasuk {
        layout: Layout::baru("Barang masuk", "stok", &pengguna)
            .dengan_pesan(param.pesan.as_deref()),
        q,
        hasil,
        produk,
        form: MasukForm::default(),
        error: ErrorForm::default(),
    })
}

/// `POST /stok/masuk`
pub async fn catat_masuk(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(form): Form<MasukForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok(data) => {
            match services::stok::barang_masuk(
                &state.db,
                data.produk_id,
                data.jumlah,
                data.harga_beli_baru,
                &data.catatan,
                pengguna.id,
            )
            .await
            {
                Ok(_) => return Ok(Redirect::to("/stok/masuk?pesan=stok-masuk").into_response()),
                Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => {
                    vec![ErrorField::baru("jumlah", pesan)]
                }
                Err(e) => return Err(e),
            }
        }
        Err(error) => error,
    };

    let produk = match form.produk_id.trim().parse::<i64>() {
        Ok(id) => Some(services::produk::ambil(&state.db, id).await?),
        Err(_) => None,
    };
    let html = render(&HalamanMasuk {
        layout: Layout::baru("Barang masuk", "stok", &pengguna),
        q: String::new(),
        hasil: Vec::new(),
        produk,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

// ---------------------------------------------------------------------------
// Penyesuaian / stok opname (pemilik)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PenyesuaianForm {
    produk_id: String,
    stok_fisik: String,
    alasan: String,
}

impl PenyesuaianForm {
    fn validasi(&self) -> Result<(i64, i32, String), Vec<ErrorField>> {
        let mut error = Vec::new();
        let produk_id = self
            .produk_id
            .trim()
            .parse::<i64>()
            .map_err(|_| error.push(ErrorField::baru("produk_id", "Pilih produk")))
            .ok();
        let stok_fisik = validasi::bilangan(&self.stok_fisik, 0, MAKS_STOK)
            .map_err(|p| error.push(ErrorField::baru("stok_fisik", p)))
            .ok();
        let alasan = validasi::teks_wajib(&self.alasan, 200)
            .map_err(|p| error.push(ErrorField::baru("alasan", p)))
            .ok();
        match (produk_id, stok_fisik, alasan) {
            (Some(id), Some(stok), Some(alasan)) => Ok((id, stok, alasan)),
            _ => Err(error),
        }
    }
}

#[derive(Template)]
#[template(path = "stok/penyesuaian.html")]
struct HalamanPenyesuaian {
    layout: Layout,
    q: String,
    hasil: Vec<Produk>,
    produk: Option<Produk>,
    form: PenyesuaianForm,
    error: ErrorForm,
}

/// `GET /stok/penyesuaian?q=&produk_id=`
pub async fn halaman_penyesuaian(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamPilihProduk>,
) -> Result<impl IntoResponse, AppError> {
    let (q, hasil, produk) = pilih_produk(&state, &param).await?;
    render(&HalamanPenyesuaian {
        layout: Layout::baru("Stok opname", "stok", &pemilik).dengan_pesan(param.pesan.as_deref()),
        q,
        hasil,
        produk,
        form: PenyesuaianForm::default(),
        error: ErrorForm::default(),
    })
}

/// `POST /stok/penyesuaian`
pub async fn catat_penyesuaian(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<PenyesuaianForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok((produk_id, stok_fisik, alasan)) => {
            match services::stok::sesuaikan_stok(
                &state.db, produk_id, stok_fisik, &alasan, pemilik.id,
            )
            .await
            {
                Ok(HasilPenyesuaian::TidakBerubah) => {
                    return Ok(Redirect::to("/stok/penyesuaian?pesan=stok-sama").into_response());
                }
                Ok(HasilPenyesuaian::Disesuaikan { .. }) => {
                    return Ok(
                        Redirect::to("/stok/penyesuaian?pesan=stok-disesuaikan").into_response()
                    );
                }
                Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => {
                    vec![ErrorField::baru("stok_fisik", pesan)]
                }
                Err(e) => return Err(e),
            }
        }
        Err(error) => error,
    };

    let produk = match form.produk_id.trim().parse::<i64>() {
        Ok(id) => Some(services::produk::ambil(&state.db, id).await?),
        Err(_) => None,
    };
    let html = render(&HalamanPenyesuaian {
        layout: Layout::baru("Stok opname", "stok", &pemilik),
        q: String::new(),
        hasil: Vec::new(),
        produk,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

// ---------------------------------------------------------------------------
// Riwayat mutasi (pemilik)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
pub struct ParamMutasi {
    produk: Option<String>,
    jenis: Option<String>,
    dari: Option<String>,
    sampai: Option<String>,
    hal: Option<String>,
}

/// Satu baris riwayat dengan waktu yang sudah dikonversi ke zona toko.
pub struct MutasiTampil {
    m: MutasiStok,
    waktu: DateTime<Tz>,
}

#[derive(Template)]
#[template(path = "stok/mutasi.html")]
struct HalamanMutasi {
    layout: Layout,
    produk: Option<Produk>,
    jenis: String,
    dari: String,
    sampai: String,
    pilihan_jenis: [JenisMutasi; 5],
    mutasi: Vec<MutasiTampil>,
    paginasi: Paginasi,
}

/// `GET /stok/mutasi?produk=&jenis=&dari=&sampai=&hal=`
pub async fn riwayat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamMutasi>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let produk_id = param.produk.as_deref().and_then(|t| t.parse::<i64>().ok());
    let jenis = param
        .jenis
        .as_deref()
        .and_then(|t| t.parse::<JenisMutasi>().ok());
    let dari = param.dari.as_deref().and_then(waktu::parse_tanggal);
    let sampai = param.sampai.as_deref().and_then(waktu::parse_tanggal);

    let filter = FilterMutasi {
        produk_id,
        jenis,
        dari: dari.map(|d| waktu::awal_hari_utc(d, zona)),
        sampai: sampai.map(|s| waktu::rentang_utc(s, s, zona).1),
    };
    let hal = nomor_halaman(param.hal.as_deref());
    let hasil = services::stok::riwayat_mutasi(&state.db, &filter, hal).await?;

    let produk = match produk_id {
        Some(id) => Some(services::produk::ambil(&state.db, id).await?),
        None => None,
    };
    let isian_produk = produk_id.map(|id| id.to_string()).unwrap_or_default();
    let isian_jenis = jenis.map(|j| j.as_str().to_string()).unwrap_or_default();
    let isian_dari = dari.map(|d| d.to_string()).unwrap_or_default();
    let isian_sampai = sampai.map(|s| s.to_string()).unwrap_or_default();
    let paginasi = Paginasi::baru(
        "/stok/mutasi",
        &[
            ("produk", &isian_produk),
            ("jenis", &isian_jenis),
            ("dari", &isian_dari),
            ("sampai", &isian_sampai),
        ],
        hasil.hal,
        hasil.ada_berikutnya,
    );

    let mutasi = hasil
        .isi
        .into_iter()
        .map(|m| MutasiTampil {
            waktu: waktu::ke_zona_toko(m.dibuat_pada, zona),
            m,
        })
        .collect();

    render(&HalamanMutasi {
        layout: Layout::baru("Riwayat mutasi stok", "stok", &pemilik),
        produk,
        jenis: isian_jenis,
        dari: isian_dari,
        sampai: isian_sampai,
        pilihan_jenis: JenisMutasi::SEMUA,
        mutasi,
        paginasi,
    })
}

// ---------------------------------------------------------------------------
// Stok menipis (semua peran)
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "stok/menipis.html")]
struct HalamanMenipis {
    layout: Layout,
    produk: Vec<Produk>,
}

/// `GET /stok/menipis`
pub async fn menipis(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
) -> Result<impl IntoResponse, AppError> {
    render(&HalamanMenipis {
        layout: Layout::baru("Stok menipis", "stok", &pengguna),
        produk: services::stok::produk_menipis(&state.db).await?,
    })
}
