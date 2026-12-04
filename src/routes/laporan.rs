//! Laporan penjualan periode dan ekspor CSV (khusus pemilik).

use askama::Template;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::laporan::{
    PenjualanHarian, PenjualanMetode, Periode, ProdukTerlaris, RincianKategori, RingkasanPenjualan,
};
use crate::services;
use crate::state::AppState;
use crate::util::waktu;
use crate::views::{Layout, filters, render};

/// Banyak produk terlaris yang ditampilkan di laporan.
const MAKS_TERLARIS_LAPORAN: i64 = 10;

#[derive(Debug, Default, Deserialize)]
pub struct ParamLaporan {
    dari: Option<String>,
    sampai: Option<String>,
}

/// Bulan berjalan: tanggal 1 sampai hari ini.
fn periode_bawaan(hari_ini: NaiveDate) -> Periode {
    Periode {
        dari: waktu::awal_bulan(hari_ini),
        sampai: hari_ini,
    }
}

/// Membaca periode dari query string. Tanpa isian berarti bulan berjalan;
/// isian yang tidak sah menghasilkan pesan.
fn baca_periode(param: &ParamLaporan, hari_ini: NaiveDate) -> Result<Periode, String> {
    let kosong = |t: &Option<String>| t.as_deref().map(str::trim).unwrap_or("").is_empty();
    if kosong(&param.dari) && kosong(&param.sampai) {
        return Ok(periode_bawaan(hari_ini));
    }
    let tanggal = |t: &Option<String>, nama: &str| {
        t.as_deref()
            .and_then(waktu::parse_tanggal)
            .ok_or_else(|| format!("Tanggal {nama} tidak valid"))
    };
    Periode::baru(
        tanggal(&param.dari, "awal")?,
        tanggal(&param.sampai, "akhir")?,
    )
}

#[derive(Template)]
#[template(path = "laporan/penjualan.html")]
struct HalamanLaporan {
    layout: Layout,
    dari: String,
    sampai: String,
    judul_periode: String,
    ringkasan: RingkasanPenjualan,
    harian: Vec<PenjualanHarian>,
    terlaris: Vec<ProdukTerlaris>,
    kategori: RincianKategori,
    metode: Vec<PenjualanMetode>,
    url_csv: String,
}

/// `GET /laporan/penjualan?dari=&sampai=`
pub async fn penjualan(
    State(state): State<AppState>,
    Pemilik(pemilik): Pemilik,
    Query(param): Query<ParamLaporan>,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let hari_ini = waktu::hari_ini(Utc::now(), zona);
    let mut layout = Layout::baru("Laporan penjualan", "laporan", &pemilik);
    let periode = match baca_periode(&param, hari_ini) {
        Ok(periode) => periode,
        Err(pesan) => {
            layout = layout.dengan_pesan_gagal(format!("{pesan}. Menampilkan bulan berjalan."));
            periode_bawaan(hari_ini)
        }
    };

    let ringkasan = services::laporan::ringkasan(&state.db, &periode, zona).await?;
    let harian = services::laporan::per_hari(&state.db, &periode, zona).await?;
    let terlaris =
        services::laporan::produk_terlaris(&state.db, &periode, zona, MAKS_TERLARIS_LAPORAN)
            .await?;
    let kategori = services::laporan::per_kategori(&state.db, &periode, zona).await?;
    let metode = services::laporan::per_metode(&state.db, &periode, zona).await?;

    render(&HalamanLaporan {
        layout,
        dari: periode.dari.to_string(),
        sampai: periode.sampai.to_string(),
        judul_periode: format!(
            "{} – {}",
            waktu::format_tanggal_saja(&periode.dari),
            waktu::format_tanggal_saja(&periode.sampai)
        ),
        ringkasan,
        harian,
        terlaris,
        kategori,
        metode,
        url_csv: format!(
            "/laporan/penjualan.csv?dari={}&sampai={}",
            periode.dari, periode.sampai
        ),
    })
}

/// `GET /laporan/penjualan.csv?dari=&sampai=`
pub async fn penjualan_csv(
    State(state): State<AppState>,
    Pemilik(_pemilik): Pemilik,
    Query(param): Query<ParamLaporan>,
) -> Result<Response, AppError> {
    let zona = state.config.zona_waktu;
    let hari_ini = waktu::hari_ini(Utc::now(), zona);
    let periode = baca_periode(&param, hari_ini).map_err(AppError::Validasi)?;
    let isi = services::laporan::csv_penjualan(&state.db, &periode, zona).await?;

    let nama_file = format!("penjualan_{}_{}.csv", periode.dari, periode.sampai);
    let header = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{nama_file}\""),
        ),
    ];
    Ok((header, isi).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(dari: &str, sampai: &str) -> ParamLaporan {
        ParamLaporan {
            dari: Some(dari.to_string()),
            sampai: Some(sampai.to_string()),
        }
    }

    #[test]
    fn periode_bawaan_bulan_berjalan_dan_isian_salah_ditolak() {
        let hari_ini = waktu::parse_tanggal("2026-12-04").unwrap();
        let bawaan = baca_periode(&ParamLaporan::default(), hari_ini).unwrap();
        assert_eq!(bawaan.dari.to_string(), "2026-12-01");
        assert_eq!(bawaan.sampai, hari_ini);
        assert_eq!(baca_periode(&param("", ""), hari_ini).unwrap(), bawaan);

        assert!(baca_periode(&param("2026-12-05", "2026-12-01"), hari_ini).is_err());
        assert!(baca_periode(&param("2025-01-01", "2026-12-04"), hari_ini).is_err());
        assert!(baca_periode(&param("kemarin", "2026-12-04"), hari_ini).is_err());
        assert!(baca_periode(&param("2026-12-01", ""), hari_ini).is_err());
    }
}
