//! Bantuan merender template Askama, data layout bersama, dan filter kustom.

use askama::Template;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;

/// Merender template menjadi HTML yang siap dikirim axum.
///
/// `impl Template` berarti "tipe apa pun yang mengimplementasikan trait
/// `Template`". Setiap struct halaman punya tipe berbeda, dan satu fungsi ini
/// bisa merender semuanya.
pub fn render(template: &impl Template) -> Result<Html<String>, AppError> {
    Ok(Html(template.render()?))
}

/// `true` jika request dikirim oleh htmx (punya header `HX-Request`).
///
/// Saat pengguna menekan tombol Back dan halaman tidak ada di cache, htmx
/// meminta halaman penuh dengan header `HX-History-Restore-Request`.
/// Request seperti itu harus dijawab dengan halaman penuh, bukan partial.
pub fn adalah_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request")
}

/// Balasan setelah aksi berhasil yang berpindah halaman.
///
/// Request htmx dibalas header `HX-Redirect` (htmx yang memindahkan halaman),
/// sedangkan form biasa dibalas redirect `303 See Other`.
pub fn arahkan(headers: &HeaderMap, url: &str) -> Response {
    if adalah_htmx(headers) {
        let mut respons = StatusCode::OK.into_response();
        if let Ok(nilai) = HeaderValue::from_str(url) {
            respons.headers_mut().insert("HX-Redirect", nilai);
        }
        respons
    } else {
        Redirect::to(url).into_response()
    }
}

/// Tautan ke halaman sebelumnya dan berikutnya untuk daftar panjang.
pub struct Paginasi {
    pub hal: i64,
    pub url_sebelumnya: Option<String>,
    pub url_berikutnya: Option<String>,
}

impl Paginasi {
    /// Membuat tautan paginasi yang tetap membawa filter yang sedang dipakai.
    ///
    /// `param` berisi pasangan nama dan nilai filter; nilai kosong dilewati.
    pub fn baru(path: &str, param: &[(&str, &str)], hal: i64, ada_berikutnya: bool) -> Paginasi {
        let url_untuk = |nomor: i64| {
            let mut query: Vec<String> = param
                .iter()
                .filter(|(_, nilai)| !nilai.is_empty())
                .map(|(nama, nilai)| format!("{nama}={}", encode_url(nilai)))
                .collect();
            query.push(format!("hal={nomor}"));
            format!("{path}?{}", query.join("&"))
        };
        Paginasi {
            hal,
            url_sebelumnya: (hal > 1).then(|| url_untuk(hal - 1)),
            url_berikutnya: ada_berikutnya.then(|| url_untuk(hal + 1)),
        }
    }
}

/// Mengubah teks menjadi aman untuk query string URL (percent-encoding).
fn encode_url(teks: &str) -> String {
    let mut hasil = String::new();
    for byte in teks.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                hasil.push(char::from(byte))
            }
            _ => hasil.push_str(&format!("%{byte:02X}")),
        }
    }
    hasil
}

/// Membaca nomor halaman dari query string; nilai tidak sah menjadi 1.
pub fn nomor_halaman(teks: Option<&str>) -> i64 {
    teks.and_then(|t| t.trim().parse::<i64>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(1)
}

/// Pesan singkat yang tampil di atas halaman.
#[derive(Debug, Clone)]
pub struct Pesan {
    /// `sukses` atau `gagal`, dipakai sebagai nama kelas CSS.
    pub jenis: &'static str,
    pub teks: String,
}

/// Memetakan kode `?pesan=<kode>` ke teks tetap.
///
/// Teks tidak pernah diambil langsung dari URL, supaya orang lain tidak bisa
/// membuat tautan yang menampilkan pesan palsu di aplikasi kita.
pub fn pesan_dari_kode(kode: &str) -> Option<Pesan> {
    let sukses = |teks: &str| {
        Some(Pesan {
            jenis: "sukses",
            teks: teks.to_string(),
        })
    };
    match kode {
        "keluar" => sukses("Anda sudah keluar."),
        "password-diganti" => sukses("Password berhasil diganti."),
        "pengguna-dibuat" => sukses("Akun berhasil dibuat."),
        "status-pengguna" => sukses("Status akun berhasil diperbarui."),
        "password-direset" => sukses("Password akun berhasil diatur ulang."),
        "produk-dibuat" => sukses("Produk berhasil ditambahkan."),
        "produk-diubah" => sukses("Produk berhasil diperbarui."),
        "status-produk" => sukses("Status produk berhasil diperbarui."),
        "kategori-dibuat" => sukses("Kategori berhasil ditambahkan."),
        "kategori-diubah" => sukses("Nama kategori berhasil diganti."),
        "kategori-dihapus" => sukses("Kategori dihapus. Produknya kini tanpa kategori."),
        "stok-masuk" => sukses("Barang masuk berhasil dicatat."),
        "stok-disesuaikan" => sukses("Stok berhasil disesuaikan."),
        "stok-sama" => sukses("Stok fisik sama dengan stok sistem; tidak ada perubahan."),
        "pengaturan-disimpan" => sukses("Pengaturan toko berhasil disimpan."),
        "transaksi-dibatalkan" => sukses("Transaksi berhasil dibatalkan dan stok dikembalikan."),
        _ => None,
    }
}

/// Data yang dibutuhkan `base.html` dan `nav.html` di setiap halaman.
pub struct Layout {
    pub judul: String,
    /// Pengguna yang sedang login; `None` di halaman login dan halaman error.
    pub pengguna: Option<PenggunaLogin>,
    /// Nama menu yang sedang aktif, misalnya `produk`, untuk menandai navigasi.
    pub menu: &'static str,
    pub pesan: Option<Pesan>,
}

impl Layout {
    /// Layout untuk halaman milik pengguna yang sudah login.
    pub fn baru(judul: impl Into<String>, menu: &'static str, pengguna: &PenggunaLogin) -> Layout {
        Layout {
            judul: judul.into(),
            pengguna: Some(pengguna.clone()),
            menu,
            pesan: None,
        }
    }

    /// Layout tanpa pengguna, misalnya untuk halaman login dan halaman error.
    pub fn tamu(judul: impl Into<String>) -> Layout {
        Layout {
            judul: judul.into(),
            pengguna: None,
            menu: "",
            pesan: None,
        }
    }

    /// Menambahkan pesan dari kode `?pesan=`, jika kodenya dikenal.
    pub fn dengan_pesan(mut self, kode: Option<&str>) -> Layout {
        self.pesan = kode.and_then(pesan_dari_kode);
        self
    }

    /// Menambahkan pesan gagal, misalnya hasil validasi yang ditolak.
    pub fn dengan_pesan_gagal(mut self, teks: impl Into<String>) -> Layout {
        self.pesan = Some(Pesan {
            jenis: "gagal",
            teks: teks.into(),
        });
        self
    }
}

/// Parameter `?pesan=<kode>` yang dibaca halaman setelah redirect.
#[derive(Debug, Default, serde::Deserialize)]
pub struct ParamPesan {
    pub pesan: Option<String>,
}

/// Filter kustom Askama.
///
/// Askama mencari filter kustom di modul bernama `filters` yang terlihat dari
/// tempat struct template didefinisikan. Karena itu setiap file `routes/*.rs`
/// yang templatenya memakai filter menulis `use crate::views::filters;`.
pub mod filters {
    use std::borrow::Borrow;

    use chrono::DateTime;
    use chrono_tz::Tz;

    use crate::util::rupiah::format_rupiah;
    use crate::util::waktu::format_tanggal;

    /// `{{ harga|rupiah }}` menampilkan `12500` sebagai `Rp12.500`.
    ///
    /// `Borrow<i64>` membuat filter ini menerima `i64` maupun `&i64`,
    /// karena Askama kadang meneruskan nilai dan kadang referensinya.
    #[askama::filter_fn]
    pub fn rupiah<T: Borrow<i64>>(nilai: T, _: &dyn askama::Values) -> askama::Result<String> {
        Ok(format_rupiah(*nilai.borrow()))
    }

    /// `{{ waktu|tanggal }}` menampilkan waktu sebagai `04/12/2026 08:37`.
    #[askama::filter_fn]
    pub fn tanggal<T: Borrow<DateTime<Tz>>>(
        nilai: T,
        _: &dyn askama::Values,
    ) -> askama::Result<String> {
        Ok(format_tanggal(nilai.borrow()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paginasi_membawa_filter_dan_melewati_nilai_kosong() {
        let p = Paginasi::baru("/produk", &[("q", "mi goreng"), ("kategori", "")], 2, true);
        assert_eq!(
            p.url_sebelumnya.as_deref(),
            Some("/produk?q=mi%20goreng&hal=1")
        );
        assert_eq!(
            p.url_berikutnya.as_deref(),
            Some("/produk?q=mi%20goreng&hal=3")
        );

        let awal = Paginasi::baru("/produk", &[], 1, false);
        assert!(awal.url_sebelumnya.is_none());
        assert!(awal.url_berikutnya.is_none());
    }

    #[test]
    fn nomor_halaman_tidak_sah_menjadi_satu() {
        assert_eq!(nomor_halaman(None), 1);
        assert_eq!(nomor_halaman(Some("3")), 3);
        assert_eq!(nomor_halaman(Some("0")), 1);
        assert_eq!(nomor_halaman(Some("abc")), 1);
    }

    #[test]
    fn kode_pesan_tidak_dikenal_diabaikan() {
        assert!(pesan_dari_kode("produk-dibuat").is_some());
        assert!(pesan_dari_kode("<script>").is_none());
    }
}
