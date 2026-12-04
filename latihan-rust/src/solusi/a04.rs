//! Jawaban latihan A4.

pub fn tambah_satuan(nama: &mut String, satuan: &str) {
    nama.push_str(" (");
    nama.push_str(satuan);
    nama.push(')');
}

pub fn kata_pertama(teks: &str) -> &str {
    match teks.find(' ') {
        Some(posisi) => &teks[..posisi],
        None => teks,
    }
}

pub fn gabung_nama(mut depan: String, belakang: &str) -> String {
    depan.push(' ');
    depan.push_str(belakang);
    depan
}
