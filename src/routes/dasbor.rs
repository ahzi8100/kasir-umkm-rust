//! Dasbor pemilik: angka hari ini, tren omzet 7 hari, produk terlaris, dan
//! stok menipis.

use askama::Template;
use axum::extract::State;
use axum::response::IntoResponse;
use chrono::{Datelike, NaiveDate, Utc, Weekday};

use crate::auth::Pemilik;
use crate::error::AppError;
use crate::models::laporan::{PenjualanHarian, Periode, ProdukTerlaris, RingkasanPenjualan};
use crate::models::produk::Produk;
use crate::services;
use crate::state::AppState;
use crate::util::waktu;
use crate::views::{Layout, filters, render};

/// Banyak produk menipis yang ditampilkan di dasbor; sisanya lewat tautan.
const MAKS_MENIPIS_DASBOR: usize = 10;

/// Satu batang grafik tren omzet.
pub struct BatangTren {
    label: String,
    omzet: i64,
    /// Lebar batang dalam persen (0–100) terhadap omzet tertinggi minggu itu.
    persen: i64,
}

/// Nama hari singkat dalam Bahasa Indonesia.
fn nama_hari(tanggal: NaiveDate) -> &'static str {
    match tanggal.weekday() {
        Weekday::Mon => "Sen",
        Weekday::Tue => "Sel",
        Weekday::Wed => "Rab",
        Weekday::Thu => "Kam",
        Weekday::Fri => "Jum",
        Weekday::Sat => "Sab",
        Weekday::Sun => "Min",
    }
}

/// Mengubah penjualan harian menjadi batang grafik. Lebar dihitung di Rust,
/// sehingga template dan CSS tidak perlu tahu cara menghitungnya.
fn buat_batang(harian: &[PenjualanHarian]) -> Vec<BatangTren> {
    let tertinggi = harian.iter().map(|h| h.omzet).max().unwrap_or(0);
    harian
        .iter()
        .map(|h| BatangTren {
            label: format!("{}, {}", nama_hari(h.tanggal), h.tanggal.format("%d/%m")),
            omzet: h.omzet,
            persen: h
                .omzet
                .checked_mul(100)
                .and_then(|n| n.checked_div(tertinggi))
                .unwrap_or(0),
        })
        .collect()
}

#[derive(Template)]
#[template(path = "dasbor/index.html")]
struct HalamanDasbor {
    layout: Layout,
    nama_toko: String,
    tanggal: String,
    hari_ini: RingkasanPenjualan,
    tren: Vec<BatangTren>,
    terlaris: Vec<ProdukTerlaris>,
    menipis: Vec<Produk>,
    jumlah_menipis: usize,
}

/// `GET /dasbor`
pub async fn index(
    State(state): State<AppState>,
    Pemilik(pengguna): Pemilik,
) -> Result<impl IntoResponse, AppError> {
    let zona = state.config.zona_waktu;
    let hari_ini = waktu::hari_ini(Utc::now(), zona);
    let periode_hari_ini = Periode::satu_hari(hari_ini);
    let seminggu = Periode::hari_terakhir(hari_ini, 7);

    let pengaturan = services::pengaturan::ambil(&state.db).await?;
    let ringkasan = services::laporan::ringkasan(&state.db, &periode_hari_ini, zona).await?;
    let harian = services::laporan::per_hari(&state.db, &seminggu, zona).await?;
    let terlaris = services::laporan::produk_terlaris(&state.db, &seminggu, zona, 5).await?;
    let mut menipis = services::stok::produk_menipis(&state.db).await?;
    let jumlah_menipis = menipis.len();
    menipis.truncate(MAKS_MENIPIS_DASBOR);

    render(&HalamanDasbor {
        layout: Layout::baru("Dasbor", "dasbor", &pengguna),
        nama_toko: pengaturan.nama_toko,
        tanggal: waktu::format_tanggal_saja(&hari_ini),
        hari_ini: ringkasan,
        tren: buat_batang(&harian),
        terlaris,
        menipis,
        jumlah_menipis,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lebar_batang_relatif_terhadap_omzet_tertinggi() {
        let hari = |tanggal: &str, omzet| PenjualanHarian {
            tanggal: waktu::parse_tanggal(tanggal).unwrap(),
            omzet,
            jumlah_transaksi: 0,
            laba_kotor: 0,
        };
        let batang = buat_batang(&[hari("2026-12-03", 20_000), hari("2026-12-04", 50_000)]);
        assert_eq!(batang[0].persen, 40);
        assert_eq!(batang[1].persen, 100);
        assert_eq!(batang[1].label, "Jum, 04/12");

        // Minggu tanpa penjualan: semua batang 0, tanpa pembagian dengan nol.
        let kosong = buat_batang(&[hari("2026-12-04", 0)]);
        assert_eq!(kosong[0].persen, 0);
    }
}
