//! Layar kasir: cari atau scan produk, kelola keranjang, dan bayar.
//!
//! Semua aksi di layar ini dikirim lewat htmx dan dibalas potongan HTML.
//! Aksi yang mengubah keranjang membalas `_keranjang.html` dengan header
//! `HX-Trigger: keranjang-berubah`, agar panel ringkasan ikut dihitung ulang.
//! Aksi yang ditolak (stok kurang, diskon salah) membalas `_pesan.html` ke
//! `#pesan-kasir` dengan status 200, karena htmx tidak menukar isi respons 4xx.

use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::Deserialize;

use crate::error::AppError;
use crate::models::keranjang::Keranjang;
use crate::models::pengguna::PenggunaLogin;
use crate::models::produk::Produk;
use crate::models::transaksi::MetodeBayar;
use crate::models::{MAKS_NOMINAL, MAKS_STOK};
use crate::services;
use crate::services::transaksi::{InputBayar, hitung_pembayaran};
use crate::state::AppState;
use crate::util::validasi;
use crate::views::{Layout, arahkan, filters, render};

// ---------------------------------------------------------------------------
// Template
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "kasir/layar.html")]
struct HalamanKasir {
    layout: Layout,
    q: String,
    produk: Vec<Produk>,
    keranjang: Keranjang,
    pilihan_metode: [MetodeBayar; 4],
}

#[derive(Template)]
#[template(path = "kasir/_hasil_cari.html")]
struct HasilCari {
    q: String,
    produk: Vec<Produk>,
}

#[derive(Template)]
#[template(path = "kasir/_keranjang.html")]
struct PanelKeranjang {
    keranjang: Keranjang,
}

#[derive(Template)]
#[template(path = "kasir/_ringkasan.html")]
struct PanelRingkasan {
    subtotal: i64,
    diskon: i64,
    total: i64,
    tunai: bool,
    /// `None` jika kembalian belum bisa dihitung (misalnya uang dibayar belum diisi).
    kembalian: Option<i64>,
    /// Petunjuk singkat jika isian pembayaran belum lengkap atau salah.
    catatan: Option<String>,
}

#[derive(Template)]
#[template(path = "kasir/_pesan.html")]
struct PesanKasir {
    teks: String,
}

// ---------------------------------------------------------------------------
// Bantuan respons
// ---------------------------------------------------------------------------

/// Keranjang terbaru, diarahkan ke `#keranjang`, plus pemicu hitung ulang ringkasan.
///
/// Header `HX-Retarget` dipakai karena respons scan semula ditujukan ke
/// `#hasil-cari`; untuk aksi lain header ini sama dengan target bawaannya.
async fn respons_keranjang(state: &AppState, pengguna_id: i64) -> Result<Response, AppError> {
    let keranjang = services::keranjang::isi(&state.db, pengguna_id).await?;
    let html = render(&PanelKeranjang { keranjang })?;
    let header = [
        ("HX-Retarget", "#keranjang"),
        ("HX-Reswap", "outerHTML"),
        ("HX-Trigger", "keranjang-berubah"),
    ];
    Ok((header, html).into_response())
}

/// Pesan penolakan untuk `#pesan-kasir`, dengan status 200 agar ditukar htmx.
fn respons_pesan(teks: impl Into<String>) -> Result<Response, AppError> {
    let html = render(&PesanKasir { teks: teks.into() })?;
    let header = [("HX-Retarget", "#pesan-kasir"), ("HX-Reswap", "innerHTML")];
    Ok((header, html).into_response())
}

/// Balasan setelah mencoba mengubah keranjang: keranjang terbaru jika berhasil,
/// atau pesan jika aturan bisnis menolaknya. Error lain diteruskan apa adanya.
async fn setelah_ubah(
    state: &AppState,
    pengguna_id: i64,
    hasil: Result<(), AppError>,
) -> Result<Response, AppError> {
    match hasil {
        Ok(()) => respons_keranjang(state, pengguna_id).await,
        Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => respons_pesan(pesan),
        Err(AppError::TidakDitemukan) => respons_pesan("Produk tidak ditemukan"),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Halaman dan pencarian
// ---------------------------------------------------------------------------

/// `GET /kasir`
pub async fn layar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
) -> Result<impl IntoResponse, AppError> {
    let keranjang = services::keranjang::isi(&state.db, pengguna.id).await?;
    render(&HalamanKasir {
        layout: Layout::baru("Kasir", "kasir", &pengguna),
        q: String::new(),
        produk: Vec::new(),
        keranjang,
        pilihan_metode: MetodeBayar::SEMUA,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct IsianCari {
    q: String,
}

/// Hasil pencarian produk aktif untuk `q`; kosong jika `q` kosong.
async fn hasil_cari(state: &AppState, q: String) -> Result<HasilCari, AppError> {
    let produk = if q.trim().is_empty() {
        Vec::new()
    } else {
        services::produk::cari_untuk_kasir(&state.db, &q).await?
    };
    Ok(HasilCari { q, produk })
}

/// `GET /kasir/cari?q=`: pencarian langsung saat kasir mengetik.
pub async fn cari(
    State(state): State<AppState>,
    _pengguna: PenggunaLogin,
    Query(isian): Query<IsianCari>,
) -> Result<impl IntoResponse, AppError> {
    render(&hasil_cari(&state, isian.q).await?)
}

/// `POST /kasir/scan`: Enter di kotak cari.
///
/// Scanner barcode mengetik kode lalu menekan Enter. Jika kodenya sama persis
/// dengan barcode produk aktif, produk itu langsung masuk keranjang. Jika
/// tidak, kasir mungkin mengetik nama, jadi tampilkan hasil pencarian.
pub async fn scan(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(isian): Form<IsianCari>,
) -> Result<Response, AppError> {
    if let Some(produk_id) = services::produk::cari_barcode_aktif(&state.db, &isian.q).await? {
        let hasil = services::keranjang::tambah(&state.db, pengguna.id, produk_id, 1).await;
        return setelah_ubah(&state, pengguna.id, hasil).await;
    }
    Ok(render(&hasil_cari(&state, isian.q).await?)?.into_response())
}

// ---------------------------------------------------------------------------
// Keranjang
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TambahForm {
    produk_id: String,
    jumlah: String,
}

/// `POST /kasir/keranjang`: tambah produk (bawaan 1 buah).
pub async fn tambah(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(form): Form<TambahForm>,
) -> Result<Response, AppError> {
    let Ok(produk_id) = form.produk_id.trim().parse::<i64>() else {
        return respons_pesan("Produk tidak dikenali");
    };
    let jumlah = if form.jumlah.trim().is_empty() {
        1
    } else {
        match validasi::bilangan(&form.jumlah, 1, MAKS_STOK) {
            Ok(jumlah) => jumlah,
            Err(pesan) => return respons_pesan(format!("Jumlah: {pesan}")),
        }
    };
    let hasil = services::keranjang::tambah(&state.db, pengguna.id, produk_id, jumlah).await;
    setelah_ubah(&state, pengguna.id, hasil).await
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct JumlahForm {
    jumlah: String,
}

/// `POST /kasir/keranjang/{produk_id}`: ganti jumlah; 0 menghapus item.
pub async fn ubah_jumlah(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Path(produk_id): Path<i64>,
    Form(form): Form<JumlahForm>,
) -> Result<Response, AppError> {
    let jumlah = match validasi::bilangan(&form.jumlah, 0, MAKS_STOK) {
        Ok(jumlah) => jumlah,
        Err(pesan) => return respons_pesan(format!("Jumlah: {pesan}")),
    };
    let hasil = services::keranjang::ubah_jumlah(&state.db, pengguna.id, produk_id, jumlah).await;
    setelah_ubah(&state, pengguna.id, hasil).await
}

/// `POST /kasir/kosongkan`
pub async fn kosongkan(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
) -> Result<Response, AppError> {
    services::keranjang::kosongkan(&state.db, pengguna.id).await?;
    respons_keranjang(&state, pengguna.id).await
}

// ---------------------------------------------------------------------------
// Ringkasan dan pembayaran
// ---------------------------------------------------------------------------

/// Isian `#form-bayar`: diskon, metode bayar, dan uang dibayar.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BayarForm {
    diskon: String,
    metode_bayar: String,
    dibayar: String,
}

impl BayarForm {
    /// Metode yang dipilih; isian kosong berarti tunai (pilihan bawaan).
    fn metode(&self) -> Result<MetodeBayar, String> {
        if self.metode_bayar.trim().is_empty() {
            return Ok(MetodeBayar::Tunai);
        }
        self.metode_bayar
            .trim()
            .parse::<MetodeBayar>()
            .map_err(|_| "Pilih metode bayar".to_string())
    }

    /// Mengubah isian teks menjadi angka. Diskon kosong berarti 0; uang
    /// dibayar kosong berarti belum diisi (`None`), dan hanya dibaca untuk tunai.
    fn baca(&self) -> Result<InputBayar, String> {
        let diskon = if self.diskon.trim().is_empty() {
            0
        } else {
            validasi::uang(&self.diskon, MAKS_NOMINAL).map_err(|p| format!("Diskon: {p}"))?
        };
        let metode_bayar = self.metode()?;
        let dibayar = if metode_bayar != MetodeBayar::Tunai || self.dibayar.trim().is_empty() {
            None
        } else {
            Some(validasi::uang(&self.dibayar, MAKS_NOMINAL).map_err(|p| format!("Dibayar: {p}"))?)
        };
        Ok(InputBayar {
            diskon,
            metode_bayar,
            dibayar,
        })
    }
}

/// `POST /kasir/ringkasan`: hitung ulang subtotal, total, dan kembalian.
///
/// Panel ini selalu tampil walaupun isian belum lengkap; masalahnya
/// ditampilkan sebagai catatan, bukan error.
pub async fn ringkasan(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    Form(form): Form<BayarForm>,
) -> Result<impl IntoResponse, AppError> {
    let keranjang = services::keranjang::isi(&state.db, pengguna.id).await?;
    let subtotal = keranjang.subtotal;
    let tunai = form.metode() == Ok(MetodeBayar::Tunai);

    let panel = match form.baca() {
        Err(pesan) => PanelRingkasan {
            subtotal,
            diskon: 0,
            total: subtotal,
            tunai,
            kembalian: None,
            catatan: Some(pesan),
        },
        Ok(input) => match hitung_pembayaran(subtotal, &input) {
            Ok(hasil) => PanelRingkasan {
                subtotal,
                diskon: hasil.diskon,
                total: hasil.total,
                tunai,
                kembalian: Some(hasil.kembalian),
                catatan: None,
            },
            Err(AppError::Validasi(pesan)) => {
                // Tetap tampilkan total setelah diskon jika diskonnya sah.
                let diskon = if (0..=subtotal).contains(&input.diskon) {
                    input.diskon
                } else {
                    0
                };
                PanelRingkasan {
                    subtotal,
                    diskon,
                    total: subtotal - diskon,
                    tunai,
                    kembalian: None,
                    // Keranjang kosong tidak perlu petunjuk soal uang dibayar.
                    catatan: (!keranjang.kosong()).then_some(pesan),
                }
            }
            Err(e) => return Err(e),
        },
    };
    render(&panel)
}

/// `POST /kasir/bayar`: buat transaksi lalu pindah ke halaman struk.
pub async fn bayar(
    State(state): State<AppState>,
    pengguna: PenggunaLogin,
    headers: HeaderMap,
    Form(form): Form<BayarForm>,
) -> Result<Response, AppError> {
    let input = match form.baca() {
        Ok(input) => input,
        Err(pesan) => return respons_pesan(pesan),
    };
    let hasil = services::transaksi::bayar(
        &state.db,
        pengguna.id,
        &input,
        Utc::now(),
        state.config.zona_waktu,
    )
    .await;
    match hasil {
        Ok(id) => Ok(arahkan(&headers, &format!("/transaksi/{id}/struk"))),
        Err(AppError::Validasi(pesan) | AppError::Konflik(pesan)) => respons_pesan(pesan),
        Err(e) => Err(e),
    }
}
