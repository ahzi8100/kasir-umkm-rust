//! Jawaban latihan A10.

pub fn lebih_panjang<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.chars().count() > a.chars().count() {
        b
    } else {
        a
    }
}

pub struct Catatan<'a> {
    pub teks: &'a str,
}

impl<'a> Catatan<'a> {
    pub fn kata(&self) -> Vec<&'a str> {
        self.teks.split_whitespace().collect()
    }
}

pub fn nama_satuan(kode: &str) -> &'static str {
    match kode {
        "pcs" => "buah",
        "kg" => "kilogram",
        "ltr" => "liter",
        _ => "lainnya",
    }
}
