//! Riwayat, detail, struk, dan pembatalan transaksi.
//!
//! Kasir hanya bisa membuka transaksinya sendiri. Aturan itu diperiksa di
//! `services::transaksi` (`daftar` dan `ambil`), jadi handler di sini cukup
//! meneruskan pengguna yang login.

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::pengaturan::PengaturanToko;
use crate::models::pengguna::{Pengguna, PenggunaLogin};
use crate::models::transaksi::{StatusTransaksi, Transaksi, TransaksiItem};
use crate::services;
use crate::services::transaksi::FilterTransaksi;
use crate::state::AppState;
use crate::util::{validasi, waktu};
use crate::views::{Layout, Paginasi, ParamPesan, arahkan, filters, nomor_halaman, render};

// ---------------------------------------------------------------------------
// Riwayat
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
pub struct ParamTransaksi {
    dari: Option<String>,
    sampai: Option<String>,
    kasir: Option<String>,
    status: Option<String>,
    hal: Option<String>,
}

/// Transaksi dengan waktu yang sudah dikonversi ke zona toko.
pub struct TransaksiTampil {
    t: Transaksi,
    waktu: DateTime<Tz>,
}

#[derive(Template)]
#[template(path = "transaksi/daftar.html")]
struct HalamanDaftarTransaksi {
    layout: Layout,
    dari: String,
    sampai: String,
    kasir: String,
    status: String,
    /// Pilihan filter kasir; hanya diisi untuk pemilik.
    pilihan_kasir: Vec<Pengguna>,
    pilihan_status: [StatusTransaksi; 2],
    transaksi: Vec<TransaksiTampil>,
    paginasi: Paginasi,
    adalah_pemilik: bool,
}

/// `GET /transaksi?dari=&sampai=&kasir=&status=&hal=`
pub async fn daftar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Query(param): Query<ParamTransaksi>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let dari = param.dari.as_deref().and_then(waktu::parse_tanggal);
    let sampai = param.sampai.as_deref().and_then(waktu::parse_tanggal);
    let kasir_id = param.kasir.as_deref().and_then(|t| t.parse::<i64>().ok());
    let status = param
        .status
        .as_deref()
        .and_then(|t| t.parse::<StatusTransaksi>().ok());

    let filter = FilterTransaksi {
        dari: dari.map(|d| waktu::awal_hari_utc(d, zona)),
        sampai: sampai.map(|s| waktu::rentang_utc(s, s, zona).1),
        kasir_id,
        status,
    };
    let hal = nomor_halaman(param.hal.as_deref());
    let hasil = services::transaksi::daftar(&state.db, &filter, &pengguna, hal).await?;

    let adalah_pemilik = pengguna.adalah_pemilik();
    let pilihan_kasir = if adalah_pemilik {
        services::pengguna::daftar(&state.db).await?
    } else {
        Vec::new()
    };

    let isian_dari = dari.map(|d| d.to_string()).unwrap_or_default();
    let isian_sampai = sampai.map(|s| s.to_string()).unwrap_or_default();
    // Kasir tidak bisa memilih kasir lain, jadi filter itu tidak dibawa ke tautan.
    let isian_kasir = kasir_id
        .filter(|_| adalah_pemilik)
        .map(|id| id.to_string())
        .unwrap_or_default();
    let isian_status = status.map(|s| s.as_str().to_string()).unwrap_or_default();
    let paginasi = Paginasi::baru(
        "/transaksi",
        &[
            ("dari", &isian_dari),
            ("sampai", &isian_sampai),
            ("kasir", &isian_kasir),
            ("status", &isian_status),
        ],
        hasil.hal,
        hasil.ada_berikutnya,
    );

    let transaksi = hasil
        .isi
        .into_iter()
        .map(|t| TransaksiTampil {
            waktu: waktu::ke_zona_toko(t.dibuat_pada, zona),
            t,
        })
        .collect();

    render(&HalamanDaftarTransaksi {
        layout: Layout::baru("Riwayat transaksi", "transaksi", &pengguna),
        dari: isian_dari,
        sampai: isian_sampai,
        kasir: isian_kasir,
        status: isian_status,
        pilihan_kasir,
        pilihan_status: StatusTransaksi::SEMUA,
        transaksi,
        paginasi,
        adalah_pemilik,
    })
}

// ---------------------------------------------------------------------------
// Detail dan pembatalan
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "transaksi/detail.html")]
struct HalamanDetailTransaksi {
    layout: Layout,
    t: Transaksi,
    item: Vec<TransaksiItem>,
    waktu: DateTime<Tz>,
    waktu_batal: Option<DateTime<Tz>>,
    adalah_pemilik: bool,
    /// Laba kotor transaksi; hanya untuk pemilik (kasir tidak melihat harga modal).
    laba_kotor: Option<i64>,
}

/// `GET /transaksi/{id}`
pub async fn detail(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Path(id): Path<i64>,
    Query(param): Query<ParamPesan>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let t = services::transaksi::ambil(&state.db, id, &pengguna).await?;
    let item = services::transaksi::item(&state.db, id).await?;
    let adalah_pemilik = pengguna.adalah_pemilik();
    let laba_kotor = if adalah_pemilik {
        services::laporan::laba_kotor(t.total, &item)
    } else {
        None
    };

    render(&HalamanDetailTransaksi {
        layout: Layout::baru(format!("Transaksi {}", t.nomor), "transaksi", &pengguna)
            .dengan_pesan(param.pesan.as_deref()),
        waktu: waktu::ke_zona_toko(t.dibuat_pada, zona),
        waktu_batal: t.dibatalkan_pada.map(|w| waktu::ke_zona_toko(w, zona)),
        t,
        item,
        adalah_pemilik,
        laba_kotor,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BatalForm {
    alasan: String,
}

/// `POST /transaksi/{id}/batal`
///
/// Alasan kosong atau transaksi yang sudah batal menghasilkan `Validasi` atau
/// `Konflik`. Untuk request htmx, middleware error menampilkannya di
/// `#pesan-htmx` dengan status 200; untuk form biasa, sebagai halaman 422.
pub async fn batal(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<BatalForm>,
) -> Result<Response, AppError> {
    let alasan = validasi::teks_wajib(&form.alasan, 200)
        .map_err(|p| AppError::Validasi(format!("Alasan pembatalan: {p}")))?;
    services::transaksi::batalkan(&state.db, id, &alasan, &pemilik, Utc::now()).await?;
    Ok(arahkan(
        &headers,
        &format!("/transaksi/{id}?pesan=transaksi-dibatalkan"),
    ))
}

// ---------------------------------------------------------------------------
// Struk
// ---------------------------------------------------------------------------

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
