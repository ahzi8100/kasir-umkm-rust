-- Kategori, katalog produk, dan jejak setiap perubahan stok.
CREATE TABLE kategori (
    id   BIGSERIAL PRIMARY KEY,
    nama TEXT NOT NULL UNIQUE
);

CREATE TABLE produk (
    id              BIGSERIAL PRIMARY KEY,
    kategori_id     BIGINT REFERENCES kategori (id) ON DELETE SET NULL,
    barcode         TEXT UNIQUE,          -- NULL jika tidak ada; jangan simpan string kosong
    nama            TEXT NOT NULL,
    satuan          TEXT NOT NULL DEFAULT 'pcs',
    harga_jual      BIGINT NOT NULL CHECK (harga_jual > 0),
    harga_beli      BIGINT NOT NULL DEFAULT 0 CHECK (harga_beli >= 0),
    stok            INTEGER NOT NULL DEFAULT 0 CHECK (stok >= 0),
    stok_minimum    INTEGER NOT NULL DEFAULT 0 CHECK (stok_minimum >= 0),
    aktif           BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now(),
    diperbarui_pada TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE mutasi_stok (
    id           BIGSERIAL PRIMARY KEY,
    produk_id    BIGINT NOT NULL REFERENCES produk (id),
    jenis        TEXT NOT NULL CHECK (jenis IN ('stok_awal', 'masuk', 'penyesuaian', 'penjualan', 'pembatalan')),
    jumlah       INTEGER NOT NULL CHECK (jumlah <> 0),   -- positif bertambah, negatif berkurang
    stok_setelah INTEGER NOT NULL CHECK (stok_setelah >= 0),
    transaksi_id BIGINT,                                 -- foreign key ditambahkan di 0004
    pengguna_id  BIGINT NOT NULL REFERENCES pengguna (id),
    catatan      TEXT NOT NULL DEFAULT '',
    dibuat_pada  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_mutasi_produk ON mutasi_stok (produk_id, dibuat_pada DESC);
