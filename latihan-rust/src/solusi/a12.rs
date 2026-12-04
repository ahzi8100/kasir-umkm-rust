//! Jawaban latihan A12.

pub fn nomor_transaksi(id: u64, tanggal: &str) -> String {
    format!("TRX-{tanggal}-{id:06}")
}

pub fn validasi_username(username: &str) -> Result<(), String> {
    let panjang = username.chars().count();
    if !(3..=32).contains(&panjang) {
        return Err("Username harus 3–32 karakter".to_string());
    }
    let karakter_sah =
        |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.';
    if !username.chars().all(karakter_sah) {
        return Err("Username hanya boleh huruf kecil, angka, _ dan .".to_string());
    }
    Ok(())
}
