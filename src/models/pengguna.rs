//! Data pengguna dan peran.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::NilaiTidakDikenal;

/// Peran pengguna. Di database disimpan sebagai `TEXT` (`pemilik` atau `kasir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peran {
    Pemilik,
    Kasir,
}

impl Peran {
    /// Teks yang disimpan di database dan dipakai di form.
    pub fn as_str(&self) -> &'static str {
        match self {
            Peran::Pemilik => "pemilik",
            Peran::Kasir => "kasir",
        }
    }
}

/// `Display` menentukan tampilan `{{ peran }}` di template.
impl fmt::Display for Peran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Peran::Pemilik => "Pemilik",
            Peran::Kasir => "Kasir",
        };
        f.write_str(label)
    }
}

impl FromStr for Peran {
    type Err = NilaiTidakDikenal;

    fn from_str(teks: &str) -> Result<Self, Self::Err> {
        match teks {
            "pemilik" => Ok(Peran::Pemilik),
            "kasir" => Ok(Peran::Kasir),
            lain => Err(NilaiTidakDikenal(lain.to_string())),
        }
    }
}

/// Dipakai sqlx lewat atribut `#[sqlx(try_from = "String")]`: kolom dibaca
/// sebagai `String`, lalu diubah menjadi `Peran`.
impl TryFrom<String> for Peran {
    type Error = NilaiTidakDikenal;

    fn try_from(teks: String) -> Result<Self, Self::Error> {
        teks.parse()
    }
}

/// Akun pengguna untuk ditampilkan. Hash password sengaja tidak ikut.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Pengguna {
    pub id: i64,
    pub username: String,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub peran: Peran,
    pub aktif: bool,
    pub dibuat_pada: DateTime<Utc>,
}

/// Pengguna yang sedang login, hasil pemeriksaan cookie sesi.
///
/// Struct ini juga menjadi *extractor* axum (lihat `src/auth/mod.rs`):
/// handler yang menerima `PenggunaLogin` otomatis menolak tamu.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PenggunaLogin {
    pub id: i64,
    pub username: String,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub peran: Peran,
}

impl PenggunaLogin {
    pub fn adalah_pemilik(&self) -> bool {
        self.peran == Peran::Pemilik
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peran_bolak_balik_dari_teks() {
        for peran in [Peran::Pemilik, Peran::Kasir] {
            assert_eq!(peran.as_str().parse::<Peran>().unwrap(), peran);
        }
        assert!("admin".parse::<Peran>().is_err());
        assert_eq!(Peran::Kasir.to_string(), "Kasir");
    }
}
