# B6 — Riwayat, pembatalan, dan laporan (tag `tahap-6`)

Toko sudah berjualan; sekarang pemilik perlu mengaudit dan memahami angkanya.
Tahap ini menambah riwayat transaksi, pembatalan yang mengembalikan stok,
dasbor, laporan periode, dan ekspor CSV.

## Hasil akhir dan cara mencobanya

```bash
git checkout tahap-6
cargo run
```

- **Dasbor**: omzet, jumlah transaksi, rata-rata, dan laba kotor hari ini; grafik
  batang 7 hari; produk terlaris; stok menipis.
- **Transaksi**: riwayat dengan filter; detail; pemilik bisa membatalkan.
- **Laporan**: angka per periode, per kategori, per metode, per hari, dan
  **Ekspor CSV**.

## Konsep Rust yang dipakai

| Konsep | Di mana | Bab |
| --- | --- | --- |
| Agregasi dengan SQL dibanding dengan iterator | `per_hari` (SQL), `per_kategori` (`try_fold`) | [A7](A07-koleksi-dan-iterator.md) |
| `BTreeMap` (map yang terurut menurut kunci) | `per_hari` | [A7](A07-koleksi-dan-iterator.md) |
| `impl Iterator` sebagai nilai kembali | `Periode::semua_tanggal` | [A8](A08-trait-dan-generic.md) |
| Trait `Display` | `MetodeBayar`, `StatusTransaksi` (label di template dan CSV) | [A8](A08-trait-dan-generic.md) |
| `collect()` ke `Result<Vec<_>, _>` | `per_hari` | [A6](A06-error.md) |
| Generic sederhana | `Halaman<Transaksi>` | [A8](A08-trait-dan-generic.md) |
| `Option` berantai: `checked_mul(..).and_then(..)` | `buat_batang` | [A5](A05-struct-dan-enum.md) |

## Langkah membangun ulang

### 1. Periode laporan sebagai tipe

```rust
// src/models/laporan.rs
pub struct Periode {
    pub dari: NaiveDate,
    pub sampai: NaiveDate,
}

impl Periode {
    pub fn baru(dari: NaiveDate, sampai: NaiveDate) -> Result<Periode, String> {
        if dari > sampai {
            return Err("Tanggal awal tidak boleh setelah tanggal akhir".to_string());
        }
        let periode = Periode { dari, sampai };
        if periode.jumlah_hari() > MAKS_HARI_LAPORAN {
            return Err(format!("Rentang laporan paling lama {MAKS_HARI_LAPORAN} hari"));
        }
        Ok(periode)
    }

    pub fn batas_utc(&self, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
        waktu::rentang_utc(self.dari, self.sampai, zona)
    }

    pub fn semua_tanggal(&self) -> impl Iterator<Item = NaiveDate> {
        self.dari.iter_days().take(self.jumlah_hari() as usize)
    }
}
```

Semua fungsi laporan menerima `&Periode`, bukan dua tanggal lepas. Periode yang
terbalik atau terlalu panjang ditolak sekali di `baru`, jadi fungsi lain tidak
perlu memeriksanya lagi.

`semua_tanggal` mengembalikan `impl Iterator<Item = NaiveDate>`: "sesuatu yang
bisa diiterasi dan menghasilkan tanggal". Pemanggil tidak perlu tahu tipe aslinya
(`Take<NaiveDateDaysIterator>`).

### 2. Ringkasan: SQL menjumlahkan, Rust menghitung sisanya

```rust
// src/services/laporan.rs
let (jumlah, omzet, modal): (i64, i64, i64) = sqlx::query_as(
    "WITH t AS (
         SELECT id, total FROM transaksi
         WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
     )
     SELECT
         (SELECT COUNT(*) FROM t),
         (SELECT COALESCE(SUM(total), 0)::BIGINT FROM t),
         (SELECT COALESCE(SUM(i.harga_beli_satuan * i.jumlah), 0)::BIGINT
          FROM transaksi_item i JOIN t ON t.id = i.transaksi_id)",
)
```

Dua detail:

- `SUM` atas `BIGINT` di PostgreSQL menghasilkan `NUMERIC`, jadi di-*cast*
  `::BIGINT` agar cocok dengan `i64`.
- `COALESCE(..., 0)` karena `SUM` atas nol baris menghasilkan `NULL`.

Rata-rata dan laba kotor dihitung di fungsi murni yang mudah dites:

```rust
pub fn hitung_ringkasan(omzet: i64, jumlah_transaksi: i64, modal: i64) -> Option<RingkasanPenjualan> {
    let rata_rata = if jumlah_transaksi == 0 { 0 } else { omzet.checked_div(jumlah_transaksi)? };
    Some(RingkasanPenjualan { omzet, jumlah_transaksi, rata_rata, laba_kotor: omzet.checked_sub(modal)? })
}
```

Pembagian bilangan bulat di Rust membuang sisa (49.000 ÷ 3 = 16.333), sesuai
aturan "dibulatkan ke bawah".

### 3. Per hari: zona waktu di SQL, hari kosong di Rust

```rust
"WITH t AS (
     SELECT id, total, (dibuat_pada AT TIME ZONE $3)::date AS tanggal
     FROM transaksi
     WHERE status = 'selesai' AND dibuat_pada >= $1 AND dibuat_pada < $2
 ) ..."
.bind(zona.name())
```

`zona.name()` menghasilkan teks `"Asia/Jakarta"`, jadi `AT TIME ZONE $3` bekerja
seperti `AT TIME ZONE 'Asia/Jakarta'`: mengubah `TIMESTAMPTZ` menjadi jam dinding WIB,
lalu `::date` mengambil tanggalnya. Transaksi 17.30 UTC tanggal 3 menjadi 00.30
WIB tanggal 4.

SQL hanya mengembalikan hari yang ada transaksinya. Grafik butuh semua hari:

```rust
let menurut_tanggal: BTreeMap<NaiveDate, (i64, i64, i64)> = baris
    .into_iter()
    .map(|(tanggal, jumlah, omzet, modal)| (tanggal, (jumlah, omzet, modal)))
    .collect();

periode
    .semua_tanggal()
    .map(|tanggal| {
        let (jumlah, omzet, modal) = menurut_tanggal.get(&tanggal).copied().unwrap_or_default();
        Ok(PenjualanHarian { tanggal, omzet, jumlah_transaksi: jumlah,
                             laba_kotor: omzet.checked_sub(modal).ok_or_else(angka_terlalu_besar)? })
    })
    .collect()
```

- `HashMap` juga bisa dipakai di sini. `BTreeMap` dipilih karena isinya terurut
  menurut tanggal, sehingga mudah diperiksa saat debugging.
- `unwrap_or_default()` bukan `unwrap()`: jika tanggal tidak ada, hasilnya
  `(0, 0, 0)`, tanpa panic.
- Closure mengembalikan `Result`, dan `.collect()` ke `Result<Vec<_>, AppError>`
  berhenti di error pertama. Ini cara iterator menangani kegagalan.

### 4. Per kategori: menjumlahkan dengan iterator

```rust
let total = baris
    .iter()
    .try_fold(0_i64, |jumlah, b| jumlah.checked_add(b.nilai))
    .and_then(|jumlah| jumlah.checked_sub(diskon))
    .ok_or_else(angka_terlalu_besar)?;
```

`try_fold` seperti `sum()`, tetapi berhenti jika closure mengembalikan `None`.
Kategori memakai subtotal item **sebelum** diskon, jadi diskon tampil sebagai
baris tersendiri, dan Σ kategori − diskon = omzet.

Kapan SQL, kapan iterator? SQL unggul untuk data besar (hanya hasil yang dikirim
ke aplikasi). Iterator unggul untuk perhitungan kecil atas data yang sudah ada di
memori, karena mudah dites tanpa database.

### 5. Pembatalan

```rust
// src/services/transaksi.rs
let status: String = sqlx::query_scalar("SELECT status FROM transaksi WHERE id = $1 FOR UPDATE")
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::TidakDitemukan)?;
if status != StatusTransaksi::Selesai.as_str() {
    return Err(AppError::Konflik("Transaksi ini sudah dibatalkan".to_string()));
}
// UPDATE status = 'batal' ..., lalu ubah_stok(+jumlah, Pembatalan) untuk setiap item
```

`FOR UPDATE` membuat dua pembatalan bersamaan berjalan bergantian. Yang kedua
membaca status `batal` dan mendapat `Konflik`, sehingga stok tidak dikembalikan
dua kali. Tes `pembatalan_bersamaan_hanya_satu_yang_berhasil` membuktikannya.

Service juga menolak kasir (`AppError::Terlarang`), walaupun rute sudah memakai
extractor `Pemilik`. Aturan bisnis tetap berlaku jika service dipanggil dari
tempat lain kelak, misalnya API JSON.

### 6. Kasir hanya melihat transaksinya sendiri

```rust
// src/services/transaksi.rs
let kasir_id = if pelihat.adalah_pemilik() { filter.kasir_id } else { Some(pelihat.id) };
```

Untuk detail, `ambil` mengembalikan `TidakDitemukan` (404), bukan `Terlarang`
(403), agar kasir tidak bisa menebak id transaksi mana yang ada.

### 7. Grafik batang tanpa library

```rust
// src/routes/dasbor.rs
persen: h.omzet.checked_mul(100).and_then(|n| n.checked_div(tertinggi)).unwrap_or(0),
```

```html
<div class="batang-wadah"><div class="batang" style="width: {{ b.persen }}%"></div></div>
```

`checked_div` mengembalikan `None` jika `tertinggi` bernilai 0 (minggu tanpa
penjualan), jadi tidak ada panic karena pembagian dengan nol.

### 8. CSV untuk Excel berbahasa Indonesia

```rust
const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
let mut penulis = csv::WriterBuilder::new()
    .delimiter(b';')
    .from_writer(BOM.to_vec());
```

- Excel berbahasa Indonesia memakai koma sebagai pemisah desimal, jadi kolom
  dipisah `;`.
- Tanpa BOM, Excel menebak encoding dan huruf seperti "é" bisa rusak.
- `from_writer` menerima apa pun yang mengimplementasikan `std::io::Write`.
  `Vec<u8>` adalah salah satunya, jadi CSV ditulis ke memori lalu dikirim.

Handler menambahkan header unduhan:

```rust
// src/routes/laporan.rs
let header = [
    (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
    (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{nama_file}\"")),
];
Ok((header, isi).into_response())
```

## Kesalahan umum

- **`mismatched types: expected i64, found BigDecimal`** atau error decode
  `NUMERIC`: tambahkan `::BIGINT` pada `SUM(...)`.
- **Transaksi pukul 00.30 masuk laporan kemarin**: pengelompokan memakai
  `dibuat_pada::date` (UTC). Pakai `(dibuat_pada AT TIME ZONE $3)::date`.
- **Grafik kosong menyebabkan panic `attempt to divide by zero`**: gunakan
  `checked_div`, bukan `/`.
- **Laporan menghitung transaksi yang dibatalkan**: setiap query wajib memuat
  `status = 'selesai'`. Tes data terkendali dengan satu transaksi batal mencegah
  regresi ini.
- **``the trait `Borrow<DateTime<Tz>>` is not implemented for `&&DateTime<Tz>` ``**:
  nilai dari `if let Some(w) = ...` adalah referensi; tulis `{{ (*w)|tanggal }}`.

## Latihan pengembangan

Tambahkan kolom **Rata-rata** (omzet ÷ jumlah transaksi) di tabel per hari.

Petunjuk:

1. Tambahkan method `PenjualanHarian::rata_rata(&self) -> i64` yang mengembalikan
   0 jika `jumlah_transaksi` 0, memakai `checked_div` dan `unwrap_or(0)`.
2. Tampilkan `{{ h.rata_rata()|rupiah }}` di `laporan/penjualan.html`.
3. Unit test di `src/models/laporan.rs`:

```rust
#[test]
fn rata_rata_harian() {
    let h = PenjualanHarian {
        tanggal: waktu::parse_tanggal("2026-12-04").unwrap(),
        omzet: 29_000,
        jumlah_transaksi: 2,
        laba_kotor: 5_000,
    };
    assert_eq!(h.rata_rata(), 14_500);
    let kosong = PenjualanHarian { omzet: 0, jumlah_transaksi: 0, ..h };
    assert_eq!(kosong.rata_rata(), 0);
}
```

## Titik periksa

```bash
git diff tahap-5 tahap-6 --stat
git diff tahap-5 tahap-6 -- src/services/laporan.rs src/services/transaksi.rs
```
