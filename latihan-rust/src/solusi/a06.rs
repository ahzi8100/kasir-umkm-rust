//! Jawaban latihan A6.

use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum ErrorBayar {
    #[error("nominal \"{0}\" bukan angka yang valid")]
    BukanAngka(String),
    #[error("nominal tidak boleh negatif")]
    Negatif,
    #[error("uang kurang Rp{kurang}")]
    UangKurang { kurang: i64 },
}

pub fn parse_nominal(teks: &str) -> Result<i64, ErrorBayar> {
    let teks = teks.trim();
    let nominal = teks
        .parse::<i64>()
        .map_err(|_| ErrorBayar::BukanAngka(teks.to_string()))?;
    if nominal < 0 {
        return Err(ErrorBayar::Negatif);
    }
    Ok(nominal)
}

pub fn kembalian(total: i64, dibayar: i64) -> Result<i64, ErrorBayar> {
    if dibayar < total {
        return Err(ErrorBayar::UangKurang {
            kurang: total - dibayar,
        });
    }
    Ok(dibayar - total)
}

pub fn bayar(total: i64, teks_dibayar: &str) -> Result<i64, ErrorBayar> {
    let dibayar = parse_nominal(teks_dibayar)?;
    kembalian(total, dibayar)
}
