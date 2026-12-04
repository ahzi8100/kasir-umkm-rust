//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod pengaturan;
pub mod pengguna;

/// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
#[derive(Debug, thiserror::Error)]
#[error("nilai tidak dikenal: {0}")]
pub struct NilaiTidakDikenal(pub String);
