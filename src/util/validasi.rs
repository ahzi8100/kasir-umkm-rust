//! Alat bantu validasi form.
//!
//! Pola yang dipakai di seluruh aplikasi: field form diterima sebagai `String`
//! dalam struct `...Form`, lalu fungsi `validasi()` mengubahnya menjadi data
//! bersih atau daftar error per field (`Vec<ErrorField>`).

use crate::util::rupiah::parse_rupiah;

/// Satu pesan error untuk satu field form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorField {
    /// Nama field, sama dengan atribut `name` di HTML.
    pub field: &'static str,
    pub pesan: String,
}

impl ErrorField {
    pub fn baru(field: &'static str, pesan: impl Into<String>) -> ErrorField {
        ErrorField {
            field,
            pesan: pesan.into(),
        }
    }
}

/// Kumpulan error untuk ditampilkan di template.
///
/// Template butuh cara mudah bertanya "apa error untuk field ini?", jadi daftar
/// error dibungkus struct kecil dengan method `untuk()`.
#[derive(Debug, Clone, Default)]
pub struct ErrorForm(pub Vec<ErrorField>);

impl ErrorForm {
    /// Pesan error pertama untuk field tertentu, jika ada.
    pub fn untuk(&self, field: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|e| e.field == field)
            .map(|e| e.pesan.as_str())
    }

    pub fn kosong(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<Vec<ErrorField>> for ErrorForm {
    fn from(daftar: Vec<ErrorField>) -> ErrorForm {
        ErrorForm(daftar)
    }
}

/// Isian teks wajib: dipangkas spasinya, tidak boleh kosong, dan dibatasi panjangnya.
pub fn teks_wajib(nilai: &str, maks: usize) -> Result<String, String> {
    let nilai = nilai.trim();
    if nilai.is_empty() {
        return Err("Wajib diisi".to_string());
    }
    if nilai.chars().count() > maks {
        return Err(format!("Maksimal {maks} karakter"));
    }
    Ok(nilai.to_string())
}

/// Isian teks opsional: boleh kosong, dibatasi panjangnya.
pub fn teks_opsional(nilai: &str, maks: usize) -> Result<String, String> {
    let nilai = nilai.trim();
    if nilai.chars().count() > maks {
        return Err(format!("Maksimal {maks} karakter"));
    }
    Ok(nilai.to_string())
}

/// Username: huruf kecil `[a-z0-9_.]`, 3–32 karakter.
///
/// Huruf besar otomatis diubah menjadi huruf kecil agar "Budi" dan "budi"
/// dianggap sama.
pub fn username(nilai: &str) -> Result<String, String> {
    let nilai = nilai.trim().to_lowercase();
    let panjang = nilai.chars().count();
    if !(3..=32).contains(&panjang) {
        return Err("Username harus 3–32 karakter".to_string());
    }
    let karakter_sah = nilai
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
    if !karakter_sah {
        return Err("Username hanya boleh huruf kecil, angka, titik, dan garis bawah".to_string());
    }
    Ok(nilai)
}

/// Password minimal 8 karakter (dan maksimal 128 agar hashing tidak disalahgunakan).
pub fn password(nilai: &str) -> Result<String, String> {
    let panjang = nilai.chars().count();
    if panjang < 8 {
        return Err("Password minimal 8 karakter".to_string());
    }
    if panjang > 128 {
        return Err("Password maksimal 128 karakter".to_string());
    }
    Ok(nilai.to_string())
}

/// Bilangan bulat dalam rentang `min..=maks`, misalnya stok atau jumlah.
pub fn bilangan(nilai: &str, min: i32, maks: i32) -> Result<i32, String> {
    let nilai = nilai.trim();
    if nilai.is_empty() {
        return Err("Wajib diisi".to_string());
    }
    let angka: i64 = nilai
        .replace('.', "")
        .parse()
        .map_err(|_| "Harus berupa bilangan bulat".to_string())?;
    if angka < i64::from(min) || angka > i64::from(maks) {
        return Err(format!("Harus antara {min} dan {maks}"));
    }
    // Aman: angka sudah pasti di dalam rentang i32.
    i32::try_from(angka).map_err(|_| "Angka terlalu besar".to_string())
}

/// Nilai uang dalam Rupiah utuh, dengan batas atas.
pub fn uang(nilai: &str, maks: i64) -> Result<i64, String> {
    let rupiah = parse_rupiah(nilai).map_err(|e| e.to_string())?;
    if rupiah > maks {
        return Err("Nilainya terlalu besar".to_string());
    }
    Ok(rupiah)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_sesuai_aturan() {
        assert_eq!(username("  Budi_01 "), Ok("budi_01".to_string()));
        assert_eq!(username("kasir.pagi"), Ok("kasir.pagi".to_string()));
        assert!(username("ab").is_err());
        assert!(username(&"a".repeat(33)).is_err());
        assert!(username("budi santoso").is_err());
        assert!(username("budi-01").is_err());
    }

    #[test]
    fn password_minimal_delapan_karakter() {
        assert!(password("1234567").is_err());
        assert!(password("12345678").is_ok());
    }

    #[test]
    fn bilangan_dalam_rentang() {
        assert_eq!(bilangan("10", 0, 100), Ok(10));
        assert_eq!(bilangan("1.000", 0, 100_000), Ok(1000));
        assert!(bilangan("-1", 0, 100).is_err());
        assert!(bilangan("abc", 0, 100).is_err());
        assert!(bilangan("", 0, 100).is_err());
        assert!(bilangan("99999999999", 0, 100).is_err());
    }

    #[test]
    fn error_form_mencari_pesan_per_field() {
        let error = ErrorForm(vec![ErrorField::baru("nama", "Wajib diisi")]);
        assert_eq!(error.untuk("nama"), Some("Wajib diisi"));
        assert_eq!(error.untuk("barcode"), None);
        assert!(!error.kosong());
    }
}
