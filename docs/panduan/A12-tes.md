# A12 — Tes

**Tujuan:** menulis tes otomatis yang memeriksa kode Anda setiap kali dijalankan.
Rust menyediakan alat tes langsung di bahasa dan `cargo`, tanpa pustaka tambahan.
Proyek kasir punya lebih dari 140 tes, dan sebuah tahap baru dianggap selesai
setelah semuanya lulus.

Contoh: `latihan-rust/examples/a12_tes.rs` (`cargo test --example a12_tes`).

## Tes unit

```rust
// latihan-rust/examples/a12_tes.rs
/// Kembalian untuk pembayaran tunai, atau None jika uangnya kurang.
fn kembalian(total: i64, dibayar: i64) -> Option<i64> {
    if dibayar < total {
        None
    } else {
        Some(dibayar - total)
    }
}

// #[cfg(test)]: modul ini hanya dikompilasi saat `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kembalian_uang_lebih() {
        assert_eq!(kembalian(11_000, 20_000), Some(9_000));
    }

    #[test]
    fn kembalian_uang_pas() {
        assert_eq!(kembalian(11_000, 11_000), Some(0));
    }

    #[test]
    fn uang_kurang_tidak_ada_kembalian() {
        assert!(kembalian(11_000, 10_000).is_none());
    }
}
```

- `#[test]` menandai fungsi sebagai tes. Tes lulus jika selesai tanpa panic.
- `#[cfg(test)]` membuat modul `tests` hanya ikut dikompilasi saat menjalankan
  tes, jadi tidak menambah ukuran program.
- `use super::*;` mengambil semua isi modul induk, termasuk fungsi privat. Tes
  unit boleh menguji fungsi privat.
- Nama tes adalah kalimat pendek tentang perilaku yang diharapkan. Saat gagal,
  namanya langsung menjelaskan apa yang rusak.

## Makro pemeriksa

| Makro | Gagal jika |
| --- | --- |
| `assert!(kondisi)` | kondisi `false` |
| `assert_eq!(a, b)` | `a != b`; menampilkan kedua nilai |
| `assert_ne!(a, b)` | `a == b` |

Semua menerima pesan tambahan: `assert_eq!(a, b, "username {u:?}")`. Pesan ini
penting di tes berbasis tabel (lihat bawah).

Tes yang *harus* panic ditandai `#[should_panic]`:

```rust
// latihan-rust/examples/a12_tes.rs
    #[test]
    #[should_panic(expected = "attempt to subtract with overflow")]
    fn contoh_tes_yang_harus_panic() {
        // Di mode debug, overflow membuat panic; tes ini memastikannya.
        let kecil = std::hint::black_box(i64::MIN);
        let _ = kecil - 1;
    }
```

## Menjalankan tes

```bash
cargo test                    # semua tes
cargo test kembalian          # hanya tes yang namanya memuat "kembalian"
cargo test --test akses       # hanya file tests/akses.rs
cargo test -- --nocapture     # tampilkan println! dari dalam tes
```

Tes berjalan paralel di beberapa thread, jadi setiap tes harus berdiri sendiri
dan tidak bergantung pada urutan.

## Tes integrasi di `tests/`

Setiap file di folder `tests/` adalah crate terpisah yang memakai pustaka Anda
dari luar, seperti pengguna sungguhan. Tes ini hanya bisa memakai yang `pub`.

```text
tests/
├── common/mod.rs     helper bersama (mod common; di setiap file tes)
├── produk.rs
├── transaksi.rs
└── akses.rs
```

`tests/common/mod.rs` ditulis sebagai folder dengan `mod.rs`, bukan
`tests/common.rs`. Dengan begitu cargo tidak menganggapnya file tes sendiri.

## Tes berbasis tabel

Jika banyak kasus memakai pemeriksaan yang sama, pisahkan **data** dari
**logika**:

```rust
// latihan-rust/src/latihan/a12.rs
    #[test]
    fn validasi_username_berbasis_tabel() {
        let kasus = [
            ("kasir1", true),
            ("siti.aminah", true),
            ("ab", false),
            ("Kasir1", false),
            // ...
        ];
        for (username, valid) in kasus {
            assert_eq!(
                validasi_username(username).is_ok(),
                valid,
                "username {username:?}"
            );
        }
    }
```

Menambah kasus cukup dengan menambah satu baris. Pesan `"username {username:?}"`
menunjukkan baris mana yang gagal.

## Tes yang dapat dipercaya

- **Tidak bergantung pada jam sistem.** Fungsi yang butuh "sekarang" menerimanya
  sebagai parameter, sehingga tes bisa memberi waktu tetap.
- **Tidak bergantung pada data tes lain.** Setiap tes menyiapkan datanya sendiri.
- **Gagal karena alasan yang benar.** Tes yang tidak pernah bisa gagal tidak
  berguna. Sesekali, rusak kodenya dengan sengaja dan pastikan tesnya gagal.

## Di proyek kasir

- Tes unit di modul yang diuji, misalnya `src/util/rupiah.rs` (format dan parse
  Rupiah), `src/util/waktu.rs`, dan `src/services/batas_login.rs` (termasuk 20
  thread bersamaan).
- `tests/common/mod.rs`: helper `app_tes`, `login`, `buat_produk`,
  `buat_transaksi`, serta `waktu_tes()` yang memberi waktu tetap
  "4 Des 2026 00.30 WIB" untuk menguji batas tanggal.
- `#[sqlx::test]`: setiap tes integrasi mendapat database PostgreSQL baru yang
  sudah dimigrasi, lalu dihapus setelah selesai. Tes tidak saling mengganggu
  walaupun berjalan paralel. Butuh database menyala dan `DATABASE_URL`.
- Tes HTTP memakai router asli lewat `buat_app(state)` dan
  `tower::ServiceExt::oneshot`, tanpa membuka port jaringan. Lihat
  [B1](B01-fondasi.md).
- `tests/akses.rs`: matriks hak akses berbasis tabel untuk semua rute
  ([B7](B07-keamanan.md)).

## Latihan

Di `latihan-rust/src/latihan/a12.rs`, lalu `cargo test a12`:

1. `nomor_transaksi(id, tanggal)`: format `TRX-20261204-000042` dengan `{id:06}`.
2. `validasi_username(username)`: aturan 3–32 karakter, huruf kecil, angka,
   `_`, `.`.
3. Setelah lulus, tambahkan minimal tiga kasus Anda sendiri ke tabel di tes
   `validasi_username_berbasis_tabel`. Coba kasus tepi seperti `"..."`,
   `"kasir_"`, dan huruf beraksen `"kasír"`.

## Ringkasan

- `#[test]` di dalam modul `#[cfg(test)]` untuk tes unit; folder `tests/` untuk tes
  integrasi.
- `assert_eq!` menampilkan kedua nilai saat gagal; tambahkan pesan untuk konteks.
- `cargo test nama` menjalankan sebagian tes; tes berjalan paralel.
- Tes berbasis tabel memisahkan data kasus dari logika pemeriksaan.
- Tes yang baik tidak bergantung pada jam sistem atau tes lain.

## Cek pemahaman

1. Apa bedanya tes unit dan tes integrasi di proyek kasir?

<details>
<summary>Jawaban</summary>

Tes unit berada di modul `#[cfg(test)] mod tests` di file yang sama dengan kodenya, dan bisa menguji fungsi privat. Tes integrasi berada di folder `tests/` dan memakai crate seperti pengguna luar: lewat router dan database sungguhan.

</details>

2. Mengapa `assert_eq!(a, b)` lebih disukai daripada `assert!(a == b)`?

<details>
<summary>Jawaban</summary>

Saat gagal, `assert_eq!` menampilkan kedua nilai (`left` dan `right`), sehingga langsung terlihat bedanya. `assert!` hanya berkata kondisinya salah.

</details>

3. Bagaimana menjalankan hanya tes yang namanya mengandung `rupiah`?

<details>
<summary>Jawaban</summary>

`cargo test rupiah`. Argumen itu menyaring tes berdasarkan nama.

</details>

4. Mengapa fungsi yang butuh waktu "sekarang" menerima `sekarang` sebagai parameter, bukan memanggil `Utc::now()` di dalamnya?

<details>
<summary>Jawaban</summary>

Agar tesnya bisa memberi waktu tetap, misalnya pukul 00.30 WIB atau akhir bulan. Hasil tes jadi sama setiap kali dijalankan, tidak bergantung pada jam saat tes berjalan.

</details>

5. Tes Anda selalu lolos. Bagaimana memastikan tes itu benar-benar memeriksa sesuatu?

<details>
<summary>Jawaban</summary>

Rusak kodenya dengan sengaja, misalnya ubah `<=` menjadi `<`, lalu jalankan tesnya. Jika tes tetap lolos, tes itu tidak memeriksa apa yang Anda kira.

</details>
