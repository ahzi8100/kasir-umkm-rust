//! Membaca dan memvalidasi konfigurasi aplikasi dari environment (`.env`).
//!
//! Aplikasi sengaja gagal start dengan pesan jelas jika ada variabel wajib yang
//! hilang atau tidak valid, supaya kesalahan konfigurasi ketahuan sejak awal.

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, bail};
use chrono_tz::Tz;

/// Seluruh konfigurasi aplikasi yang sudah divalidasi.
///
/// Sengaja tidak memakai `#[derive(Debug)]`: struct ini menyimpan password
/// pemilik, dan kita tidak mau password itu ikut tercetak ke log.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub alamat_server: SocketAddr,
    /// URL publik tanpa garis miring di akhir, misalnya `http://localhost:3000`.
    pub base_url: String,
    pub zona_waktu: Tz,
    pub lama_sesi_jam: i64,
    pub cookie_secure: bool,
    pub pemilik_username: Option<String>,
    pub pemilik_password: Option<String>,
    pub static_dir: PathBuf,
}

impl Config {
    /// Membaca konfigurasi dari variabel environment proses.
    pub fn dari_env() -> anyhow::Result<Config> {
        Config::dari_sumber(|nama| std::env::var(nama).ok())
    }

    /// Membaca konfigurasi dari sumber apa pun.
    ///
    /// `ambil` adalah closure yang menerima nama variabel dan mengembalikan
    /// nilainya. Dengan cara ini tes bisa memberi nilai dari `HashMap` tanpa
    /// mengubah environment proses yang dipakai bersama oleh semua tes.
    pub fn dari_sumber(ambil: impl Fn(&str) -> Option<String>) -> anyhow::Result<Config> {
        // Nilai kosong ("") diperlakukan sama dengan tidak diisi.
        let baca = |nama: &str| {
            ambil(nama)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let database_url = baca("DATABASE_URL").context("DATABASE_URL wajib diisi")?;

        let alamat_server: SocketAddr = baca("ALAMAT_SERVER")
            .unwrap_or_else(|| "0.0.0.0:3000".to_string())
            .parse()
            .context("ALAMAT_SERVER harus berbentuk host:port, misalnya 0.0.0.0:3000")?;

        let base_url = baca("BASE_URL").unwrap_or_else(|| "http://localhost:3000".to_string());
        if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
            bail!("BASE_URL harus diawali http:// atau https://");
        }
        let base_url = base_url.trim_end_matches('/').to_string();

        let zona_waktu: Tz = baca("ZONA_WAKTU")
            .unwrap_or_else(|| "Asia/Jakarta".to_string())
            .parse()
            .map_err(|_| anyhow::anyhow!("ZONA_WAKTU tidak dikenal, contoh: Asia/Jakarta"))?;

        let lama_sesi_jam: i64 = baca("LAMA_SESI_JAM")
            .unwrap_or_else(|| "12".to_string())
            .parse()
            .context("LAMA_SESI_JAM harus berupa angka jam")?;
        if !(1..=720).contains(&lama_sesi_jam) {
            bail!("LAMA_SESI_JAM harus antara 1 dan 720 jam");
        }

        let cookie_secure = match baca("COOKIE_SECURE").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => bail!("COOKIE_SECURE harus bernilai true atau false"),
        };

        let pemilik_username = baca("PEMILIK_USERNAME");
        let pemilik_password = baca("PEMILIK_PASSWORD");
        if let Some(password) = &pemilik_password
            && password.chars().count() < 8
        {
            bail!("PEMILIK_PASSWORD minimal 8 karakter");
        }

        let static_dir = PathBuf::from(baca("STATIC_DIR").unwrap_or_else(|| "static".to_string()));

        Ok(Config {
            database_url,
            alamat_server,
            base_url,
            zona_waktu,
            lama_sesi_jam,
            cookie_secure,
            pemilik_username,
            pemilik_password,
            static_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn dari_map(pasangan: &[(&str, &str)]) -> anyhow::Result<Config> {
        let map: HashMap<String, String> = pasangan
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::dari_sumber(|nama| map.get(nama).cloned())
    }

    #[test]
    fn nilai_bawaan_dipakai_jika_tidak_diisi() {
        let config = dari_map(&[("DATABASE_URL", "postgres://a@b/c")]).unwrap();
        assert_eq!(config.alamat_server.to_string(), "0.0.0.0:3000");
        assert_eq!(config.base_url, "http://localhost:3000");
        assert_eq!(config.zona_waktu, chrono_tz::Asia::Jakarta);
        assert_eq!(config.lama_sesi_jam, 12);
        assert!(!config.cookie_secure);
        assert!(config.pemilik_username.is_none());
    }

    #[test]
    fn database_url_wajib() {
        let error = dari_map(&[]).err().unwrap();
        assert!(error.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn nilai_tidak_valid_ditolak() {
        let dasar = ("DATABASE_URL", "postgres://a@b/c");
        assert!(dari_map(&[dasar, ("ZONA_WAKTU", "Mars/Olympus")]).is_err());
        assert!(dari_map(&[dasar, ("LAMA_SESI_JAM", "0")]).is_err());
        assert!(dari_map(&[dasar, ("COOKIE_SECURE", "ya")]).is_err());
        assert!(dari_map(&[dasar, ("BASE_URL", "localhost")]).is_err());
        assert!(dari_map(&[dasar, ("PEMILIK_PASSWORD", "pendek")]).is_err());
    }

    #[test]
    fn base_url_tanpa_garis_miring_akhir() {
        let config = dari_map(&[
            ("DATABASE_URL", "postgres://a@b/c"),
            ("BASE_URL", "https://toko.contoh.id/"),
        ])
        .unwrap();
        assert_eq!(config.base_url, "https://toko.contoh.id");
    }
}
