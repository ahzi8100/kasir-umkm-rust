//! Format dan parse uang Rupiah.
//!
//! Uang selalu disimpan sebagai `i64` berisi Rupiah utuh, tidak pernah `f64`,
//! karena bilangan pecahan biner tidak bisa menyimpan semua nilai desimal
//! dengan tepat (misalnya `0.1 + 0.2 != 0.3`).

/// Mengubah angka Rupiah menjadi teks tampilan.
///
/// `12500` menjadi `Rp12.500`, dan `-2500` menjadi `-Rp2.500`.
pub fn format_rupiah(nilai: i64) -> String {
    // `unsigned_abs()` dipakai karena `i64::MIN.abs()` akan overflow:
    // nilai positif terbesar `i64` satu lebih kecil dari nilai negatif terkecilnya.
    let angka = nilai.unsigned_abs().to_string();
    let panjang = angka.len();

    let mut hasil = String::with_capacity(panjang + panjang / 3);
    for (i, c) in angka.chars().enumerate() {
        // Sisipkan titik setiap tiga digit, dihitung dari kanan.
        if i > 0 && (panjang - i).is_multiple_of(3) {
            hasil.push('.');
        }
        hasil.push(c);
    }

    if nilai < 0 {
        format!("-Rp{hasil}")
    } else {
        format!("Rp{hasil}")
    }
}

/// Alasan teks uang tidak bisa dibaca.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ErrorRupiah {
    #[error("Wajib diisi")]
    Kosong,
    #[error("Jangan memakai koma; tulis misalnya 12500 atau 12.500")]
    Koma,
    #[error("Tidak boleh negatif")]
    Negatif,
    #[error("Harus berupa angka, misalnya 12500 atau 12.500")]
    BukanAngka,
    #[error("Nilainya terlalu besar")]
    TerlaluBesar,
}

/// Membaca teks uang dari form.
///
/// Menerima `12500`, `12.500`, atau `Rp 12.500`. Awalan `Rp`, spasi, dan titik
/// dibuang lalu sisanya di-parse. Koma dan nilai negatif ditolak.
pub fn parse_rupiah(teks: &str) -> Result<i64, ErrorRupiah> {
    let teks = teks.trim();
    if teks.is_empty() {
        return Err(ErrorRupiah::Kosong);
    }
    if teks.contains(',') {
        return Err(ErrorRupiah::Koma);
    }
    if teks.contains('-') {
        return Err(ErrorRupiah::Negatif);
    }

    let tanpa_rp = teks.replace("Rp", "").replace("rp", "").replace("RP", "");
    let angka: String = tanpa_rp
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect();

    if angka.is_empty() {
        return Err(ErrorRupiah::Kosong);
    }
    if !angka.chars().all(|c| c.is_ascii_digit()) {
        return Err(ErrorRupiah::BukanAngka);
    }
    // Semua karakter sudah pasti digit, jadi satu-satunya kemungkinan gagal
    // adalah angka yang terlalu besar untuk `i64`.
    angka.parse::<i64>().map_err(|_| ErrorRupiah::TerlaluBesar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rupiah_sesuai_contoh() {
        assert_eq!(format_rupiah(0), "Rp0");
        assert_eq!(format_rupiah(500), "Rp500");
        assert_eq!(format_rupiah(1000), "Rp1.000");
        assert_eq!(format_rupiah(12500), "Rp12.500");
        assert_eq!(format_rupiah(1500000), "Rp1.500.000");
        assert_eq!(format_rupiah(-2500), "-Rp2.500");
        assert_eq!(format_rupiah(-100), "-Rp100");
    }

    #[test]
    fn format_rupiah_nilai_ekstrem_tidak_panik() {
        assert_eq!(format_rupiah(i64::MAX), "Rp9.223.372.036.854.775.807");
        assert_eq!(format_rupiah(i64::MIN), "-Rp9.223.372.036.854.775.808");
    }

    #[test]
    fn parse_rupiah_menerima_berbagai_bentuk() {
        assert_eq!(parse_rupiah("12500"), Ok(12500));
        assert_eq!(parse_rupiah("12.500"), Ok(12500));
        assert_eq!(parse_rupiah("Rp 12.500"), Ok(12500));
        assert_eq!(parse_rupiah("Rp12.500"), Ok(12500));
        assert_eq!(parse_rupiah("  rp 1.000.000 "), Ok(1_000_000));
        assert_eq!(parse_rupiah("0"), Ok(0));
    }

    #[test]
    fn parse_rupiah_menolak_input_salah() {
        assert_eq!(parse_rupiah(""), Err(ErrorRupiah::Kosong));
        assert_eq!(parse_rupiah("Rp"), Err(ErrorRupiah::Kosong));
        assert_eq!(parse_rupiah("12,5"), Err(ErrorRupiah::Koma));
        assert_eq!(parse_rupiah("-2500"), Err(ErrorRupiah::Negatif));
        assert_eq!(parse_rupiah("dua ribu"), Err(ErrorRupiah::BukanAngka));
        assert_eq!(parse_rupiah("1e5"), Err(ErrorRupiah::BukanAngka));
        assert_eq!(
            parse_rupiah("99999999999999999999"),
            Err(ErrorRupiah::TerlaluBesar)
        );
    }
}
