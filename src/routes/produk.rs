//! Daftar, pencarian, tambah, dan ubah produk.
//!
//! Semua pengguna bisa melihat daftar produk; hanya pemilik yang bisa mengubahnya.

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::{Kategori, Produk};
use crate::models::{MAKS_HARGA, MAKS_STOK};
use crate::routes::AktifForm;
use crate::services;
use crate::services::produk::{DataProduk, FilterKategori, FilterProduk, FilterStatus};
use crate::state::AppState;
use crate::util::validasi::{self, ErrorField, ErrorForm};
use crate::views::{Layout, Paginasi, adalah_htmx, filters, nomor_halaman, render};

/// Parameter query string `GET /produk`.
#[derive(Debug, Default, Deserialize)]
pub struct ParamProduk {
    q: Option<String>,
    kategori: Option<String>,
    status: Option<String>,
    hal: Option<String>,
    pesan: Option<String>,
}

/// Isian filter apa adanya, untuk diisikan kembali ke form filter.
pub struct IsianFilter {
    q: String,
    kategori: String,
    status: String,
}

/// Mengubah parameter URL menjadi filter. Nilai yang tidak dikenal diabaikan
/// (memakai bawaan), karena URL bisa diketik bebas oleh siapa saja.
fn baca_filter(param: &ParamProduk) -> (FilterProduk, IsianFilter) {
    let q = param.q.clone().unwrap_or_default();
    let kategori_teks = param.kategori.clone().unwrap_or_default();
    let kategori = match kategori_teks.as_str() {
        "" => FilterKategori::Semua,
        "tanpa" => FilterKategori::TanpaKategori,
        teks => teks
            .parse::<i64>()
            .map(FilterKategori::Id)
            .unwrap_or(FilterKategori::Semua),
    };
    let (status, status_teks) = match param.status.as_deref() {
        Some("nonaktif") => (FilterStatus::Nonaktif, "nonaktif"),
        Some("semua") => (FilterStatus::Semua, "semua"),
        _ => (FilterStatus::Aktif, "aktif"),
    };
    (
        FilterProduk {
            kata: q.clone(),
            kategori,
            status,
        },
        IsianFilter {
            q,
            kategori: kategori_teks,
            status: status_teks.to_string(),
        },
    )
}

#[derive(Template)]
#[template(path = "produk/daftar.html")]
struct HalamanDaftarProduk {
    layout: Layout,
    filter: IsianFilter,
    kategori: Vec<Kategori>,
    produk: Vec<Produk>,
    paginasi: Paginasi,
    boleh_kelola: bool,
}

/// Partial tabel produk untuk pencarian langsung (htmx).
#[derive(Template)]
#[template(path = "produk/_tabel.html")]
struct TabelProduk {
    produk: Vec<Produk>,
    paginasi: Paginasi,
    boleh_kelola: bool,
}

/// Partial satu baris produk untuk aksi aktif/nonaktif (htmx).
#[derive(Template)]
#[template(path = "produk/_baris.html")]
struct BarisProduk {
    p: Produk,
    boleh_kelola: bool,
}

/// `GET /produk?q=&kategori=&status=&hal=`
pub async fn daftar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    headers: HeaderMap,
    Query(param): Query<ParamProduk>,
) -> Result<Response, AppError> {
    let (filter, isian) = baca_filter(&param);
    let hal = nomor_halaman(param.hal.as_deref());
    let hasil = services::produk::cari(&state.db, &filter, hal).await?;
    let paginasi = Paginasi::baru(
        "/produk",
        &[
            ("q", &isian.q),
            ("kategori", &isian.kategori),
            ("status", &isian.status),
        ],
        hasil.hal,
        hasil.ada_berikutnya,
    );
    let boleh_kelola = pengguna.adalah_pemilik();

    let mut respons = if adalah_htmx(&headers) {
        render(&TabelProduk {
            produk: hasil.isi,
            paginasi,
            boleh_kelola,
        })?
        .into_response()
    } else {
        render(&HalamanDaftarProduk {
            layout: Layout::baru("Produk", "produk", &pengguna)
                .dengan_pesan(param.pesan.as_deref()),
            filter: isian,
            kategori: services::produk::daftar_kategori(&state.db).await?,
            produk: hasil.isi,
            paginasi,
            boleh_kelola,
        })?
        .into_response()
    };
    // URL yang sama menghasilkan isi berbeda menurut header HX-Request.
    // `Vary` memberi tahu browser agar tidak tertukar saat memakai cache.
    respons
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("HX-Request"));
    Ok(respons)
}

/// Isian form produk apa adanya dari browser.
///
/// `#[serde(default)]` membuat field yang tidak dikirim menjadi string kosong,
/// misalnya `stok_awal` yang tidak ada di form ubah.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProdukForm {
    nama: String,
    barcode: String,
    kategori_id: String,
    satuan: String,
    harga_jual: String,
    harga_beli: String,
    stok_awal: String,
    stok_minimum: String,
}

impl ProdukForm {
    fn dari_produk(p: &Produk) -> ProdukForm {
        ProdukForm {
            nama: p.nama.clone(),
            barcode: p.barcode.clone().unwrap_or_default(),
            kategori_id: p.kategori_id.map(|id| id.to_string()).unwrap_or_default(),
            satuan: p.satuan.clone(),
            harga_jual: p.harga_jual.to_string(),
            harga_beli: p.harga_beli.to_string(),
            stok_awal: String::new(),
            stok_minimum: p.stok_minimum.to_string(),
        }
    }

    /// Memeriksa isian. Hasilnya data produk dan stok awal (0 jika kosong).
    fn validasi(&self) -> Result<(DataProduk, i32), Vec<ErrorField>> {
        let mut error = Vec::new();

        let nama = validasi::teks_wajib(&self.nama, 200)
            .map_err(|p| error.push(ErrorField::baru("nama", p)))
            .ok();
        let barcode = validasi::teks_opsional(&self.barcode, 64)
            .map_err(|p| error.push(ErrorField::baru("barcode", p)))
            .ok();
        let kategori_id = match self.kategori_id.trim() {
            "" => Some(None),
            teks => teks
                .parse::<i64>()
                .map(Some)
                .map_err(|_| error.push(ErrorField::baru("kategori_id", "Kategori tidak valid")))
                .ok(),
        };
        let satuan = validasi::teks_wajib(&self.satuan, 20)
            .map_err(|p| error.push(ErrorField::baru("satuan", p)))
            .ok();
        let harga_jual = validasi::uang(&self.harga_jual, MAKS_HARGA)
            .and_then(|h| {
                if h > 0 {
                    Ok(h)
                } else {
                    Err("Harga jual harus lebih dari 0".to_string())
                }
            })
            .map_err(|p| error.push(ErrorField::baru("harga_jual", p)))
            .ok();
        let harga_beli = if self.harga_beli.trim().is_empty() {
            Some(0)
        } else {
            validasi::uang(&self.harga_beli, MAKS_HARGA)
                .map_err(|p| error.push(ErrorField::baru("harga_beli", p)))
                .ok()
        };
        let stok_awal = bilangan_opsional(&self.stok_awal)
            .map_err(|p| error.push(ErrorField::baru("stok_awal", p)))
            .ok();
        let stok_minimum = bilangan_opsional(&self.stok_minimum)
            .map_err(|p| error.push(ErrorField::baru("stok_minimum", p)))
            .ok();

        match (
            nama,
            barcode,
            kategori_id,
            satuan,
            harga_jual,
            harga_beli,
            stok_awal,
            stok_minimum,
        ) {
            (
                Some(nama),
                Some(barcode),
                Some(kategori_id),
                Some(satuan),
                Some(harga_jual),
                Some(harga_beli),
                Some(stok_awal),
                Some(stok_minimum),
            ) => Ok((
                DataProduk {
                    kategori_id,
                    barcode: Some(barcode),
                    nama,
                    satuan,
                    harga_jual,
                    harga_beli,
                    stok_minimum,
                },
                stok_awal,
            )),
            _ => Err(error),
        }
    }
}

/// Bilangan 0 sampai `MAKS_STOK`; isian kosong dianggap 0.
fn bilangan_opsional(teks: &str) -> Result<i32, String> {
    if teks.trim().is_empty() {
        Ok(0)
    } else {
        validasi::bilangan(teks, 0, MAKS_STOK)
    }
}

#[derive(Template)]
#[template(path = "produk/form.html")]
struct HalamanFormProduk {
    layout: Layout,
    /// URL tujuan form: `/produk` untuk tambah, `/produk/{id}` untuk ubah.
    aksi: String,
    baru: bool,
    stok_sekarang: Option<i32>,
    kategori: Vec<Kategori>,
    form: ProdukForm,
    error: ErrorForm,
}

/// `GET /produk/baru`
pub async fn form_baru(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
) -> Result<impl IntoResponse, AppError> {
    render(&HalamanFormProduk {
        layout: Layout::baru("Tambah produk", "produk", &pemilik),
        aksi: "/produk".to_string(),
        baru: true,
        stok_sekarang: None,
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form: ProdukForm {
            satuan: "pcs".to_string(),
            ..ProdukForm::default()
        },
        error: ErrorForm::default(),
    })
}

/// Mengubah error dari service menjadi error per field, jika memungkinkan.
fn error_ke_field(error: AppError) -> Result<Vec<ErrorField>, AppError> {
    match error {
        // Constraint UNIQUE di tabel produk hanya ada di barcode.
        AppError::Konflik(pesan) => Ok(vec![ErrorField::baru("barcode", pesan)]),
        // Foreign key yang mungkin dilanggar hanya kategori.
        AppError::Validasi(pesan) => Ok(vec![ErrorField::baru("kategori_id", pesan)]),
        lain => Err(lain),
    }
}

/// `POST /produk`
pub async fn buat(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Form(form): Form<ProdukForm>,
) -> Result<Response, AppError> {
    let error = match form.validasi() {
        Ok((data, stok_awal)) => {
            match services::produk::buat(&state.db, &data, stok_awal, pemilik.id).await {
                Ok(_) => return Ok(Redirect::to("/produk?pesan=produk-dibuat").into_response()),
                Err(e) => error_ke_field(e)?,
            }
        }
        Err(error) => error,
    };

    let html = render(&HalamanFormProduk {
        layout: Layout::baru("Tambah produk", "produk", &pemilik),
        aksi: "/produk".to_string(),
        baru: true,
        stok_sekarang: None,
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

/// `GET /produk/{id}/ubah`
pub async fn form_ubah(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let produk = services::produk::ambil(&state.db, id).await?;
    render(&HalamanFormProduk {
        layout: Layout::baru(format!("Ubah {}", produk.nama), "produk", &pemilik),
        aksi: format!("/produk/{id}"),
        baru: false,
        stok_sekarang: Some(produk.stok),
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form: ProdukForm::dari_produk(&produk),
        error: ErrorForm::default(),
    })
}

/// `POST /produk/{id}`: mengubah data produk tanpa menyentuh stok.
pub async fn ubah(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    Form(form): Form<ProdukForm>,
) -> Result<Response, AppError> {
    // Field stok_awal (jika ada yang mengirimnya) sengaja diabaikan.
    let error = match form.validasi() {
        Ok((data, _stok_awal_diabaikan)) => {
            match services::produk::ubah(&state.db, id, &data).await {
                Ok(()) => return Ok(Redirect::to("/produk?pesan=produk-diubah").into_response()),
                Err(e) => error_ke_field(e)?,
            }
        }
        Err(error) => error,
    };

    let produk = services::produk::ambil(&state.db, id).await?;
    let html = render(&HalamanFormProduk {
        layout: Layout::baru(format!("Ubah {}", produk.nama), "produk", &pemilik),
        aksi: format!("/produk/{id}"),
        baru: false,
        stok_sekarang: Some(produk.stok),
        kategori: services::produk::daftar_kategori(&state.db).await?,
        form,
        error: ErrorForm(error),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, html).into_response())
}

/// `POST /produk/{id}/aktif`
pub async fn atur_aktif(
    State(state): State<AppState>,
    Pemilik(_pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<AktifForm>,
) -> Result<Response, AppError> {
    let produk = services::produk::atur_aktif(&state.db, id, form.nilai()).await?;
    if adalah_htmx(&headers) {
        Ok(render(&BarisProduk {
            p: produk,
            boleh_kelola: true,
        })?
        .into_response())
    } else {
        Ok(Redirect::to("/produk?pesan=status-produk").into_response())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_sah() -> ProdukForm {
        ProdukForm {
            nama: "Mi instan goreng".to_string(),
            barcode: " 899000 ".to_string(),
            kategori_id: String::new(),
            satuan: "bungkus".to_string(),
            harga_jual: "Rp 3.500".to_string(),
            harga_beli: "2900".to_string(),
            stok_awal: "24".to_string(),
            stok_minimum: String::new(),
        }
    }

    #[test]
    fn form_sah_menghasilkan_data_bersih() {
        let (data, stok_awal) = form_sah().validasi().unwrap();
        assert_eq!(data.nama, "Mi instan goreng");
        assert_eq!(data.barcode.as_deref(), Some("899000"));
        assert_eq!(data.kategori_id, None);
        assert_eq!(data.harga_jual, 3500);
        assert_eq!(data.harga_beli, 2900);
        assert_eq!(data.stok_minimum, 0);
        assert_eq!(stok_awal, 24);
    }

    #[test]
    fn form_salah_menghasilkan_error_per_field() {
        let form = ProdukForm {
            nama: "  ".to_string(),
            harga_jual: "0".to_string(),
            harga_beli: "12,5".to_string(),
            stok_awal: "-3".to_string(),
            kategori_id: "abc".to_string(),
            ..form_sah()
        };
        let error = ErrorForm(form.validasi().unwrap_err());
        assert!(error.untuk("nama").is_some());
        assert!(error.untuk("harga_jual").is_some());
        assert!(error.untuk("harga_beli").is_some());
        assert!(error.untuk("stok_awal").is_some());
        assert!(error.untuk("kategori_id").is_some());
        assert!(error.untuk("satuan").is_none());
    }
}
