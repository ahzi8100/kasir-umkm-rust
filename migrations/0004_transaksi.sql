-- Keranjang per kasir, transaksi penjualan, dan item transaksi.
CREATE TABLE keranjang_item (
    pengguna_id      BIGINT NOT NULL REFERENCES pengguna (id) ON DELETE CASCADE,
    produk_id        BIGINT NOT NULL REFERENCES produk (id) ON DELETE CASCADE,
    jumlah           INTEGER NOT NULL CHECK (jumlah > 0),
    ditambahkan_pada TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (pengguna_id, produk_id)
);

CREATE TABLE transaksi (
    id              BIGSERIAL PRIMARY KEY,
    nomor           TEXT NOT NULL UNIQUE,   -- TRX-20261204-000123
    kasir_id        BIGINT NOT NULL REFERENCES pengguna (id),
    subtotal        BIGINT NOT NULL CHECK (subtotal >= 0),
    diskon          BIGINT NOT NULL DEFAULT 0 CHECK (diskon >= 0),
    total           BIGINT NOT NULL,
    metode_bayar    TEXT NOT NULL CHECK (metode_bayar IN ('tunai', 'qris', 'transfer', 'debit')),
    dibayar         BIGINT NOT NULL,
    kembalian       BIGINT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'selesai' CHECK (status IN ('selesai', 'batal')),
    alasan_batal    TEXT,
    dibatalkan_oleh BIGINT REFERENCES pengguna (id),
    dibatalkan_pada TIMESTAMPTZ,
    dibuat_pada     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT cek_total CHECK (diskon <= subtotal AND total = subtotal - diskon),
    CONSTRAINT cek_bayar CHECK (dibayar >= total AND kembalian = dibayar - total),
    CONSTRAINT cek_batal CHECK (
        status = 'selesai'
        OR (alasan_batal IS NOT NULL AND dibatalkan_oleh IS NOT NULL AND dibatalkan_pada IS NOT NULL)
    )
);

CREATE INDEX idx_transaksi_waktu ON transaksi (dibuat_pada);
CREATE INDEX idx_transaksi_kasir ON transaksi (kasir_id, dibuat_pada);

CREATE TABLE transaksi_item (
    id                BIGSERIAL PRIMARY KEY,
    transaksi_id      BIGINT NOT NULL REFERENCES transaksi (id),
    produk_id         BIGINT NOT NULL REFERENCES produk (id),
    nama_produk       TEXT NOT NULL,       -- salinan saat transaksi
    harga_satuan      BIGINT NOT NULL CHECK (harga_satuan > 0),
    harga_beli_satuan BIGINT NOT NULL CHECK (harga_beli_satuan >= 0),
    jumlah            INTEGER NOT NULL CHECK (jumlah > 0),
    subtotal          BIGINT NOT NULL,
    CONSTRAINT cek_subtotal_item CHECK (subtotal = harga_satuan * jumlah)
);

CREATE INDEX idx_item_transaksi ON transaksi_item (transaksi_id);
CREATE INDEX idx_item_produk ON transaksi_item (produk_id);

ALTER TABLE mutasi_stok
    ADD CONSTRAINT fk_mutasi_transaksi FOREIGN KEY (transaksi_id) REFERENCES transaksi (id);
