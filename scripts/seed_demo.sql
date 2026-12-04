-- Data demo: 5 kategori dan 25 produk warung beserta mutasi stok awalnya.
--
-- Jalankan SETELAH aplikasi pernah start sekali (akun pemilik sudah dibuat):
--   docker compose exec -T db psql -U kasir -d kasir < scripts/seed_demo.sql
--
-- Hanya untuk database yang belum punya produk; jika sudah ada, skrip berhenti.

\set ON_ERROR_STOP on

BEGIN;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pengguna WHERE peran = 'pemilik') THEN
        RAISE EXCEPTION 'Belum ada akun pemilik. Jalankan aplikasi sekali dulu (cargo run).';
    END IF;
    IF EXISTS (SELECT 1 FROM produk) THEN
        RAISE EXCEPTION 'Tabel produk sudah berisi data. Seed demo hanya untuk database kosong.';
    END IF;
END $$;

INSERT INTO kategori (nama) VALUES
    ('Makanan'),
    ('Minuman'),
    ('Sembako'),
    ('Kebutuhan Rumah'),
    ('Perawatan Diri');

-- Kolom: kategori, barcode, nama, satuan, harga jual, harga beli, stok, stok minimum.
-- Beberapa produk sengaja di bawah stok minimum agar halaman stok menipis berisi.
WITH data (nama_kategori, barcode, nama, satuan, harga_jual, harga_beli, stok, stok_minimum) AS (
    VALUES
    ('Makanan',         '8990000000011', 'Mi instan goreng',          'bungkus', 3500,  2900,  120, 24),
    ('Makanan',         '8990000000028', 'Mi instan kuah ayam',       'bungkus', 3200,  2650,  96,  24),
    ('Makanan',         '8990000000035', 'Biskuit kelapa 200 g',      'bungkus', 9500,  7800,  15,  10),
    ('Makanan',         NULL,            'Roti tawar',                'bungkus', 16000, 13500, 4,   5),
    ('Makanan',         NULL,            'Kacang tanah 100 g',        'bungkus', 6000,  4800,  30,  10),
    ('Makanan',         '8990000000042', 'Wafer cokelat',             'pcs',     2000,  1500,  48,  12),
    ('Minuman',         '8990000000059', 'Air mineral 600 ml',        'botol',   4000,  2800,  72,  24),
    ('Minuman',         '8990000000066', 'Air mineral 1,5 L',         'botol',   7000,  5200,  36,  12),
    ('Minuman',         '8990000000073', 'Teh kotak 250 ml',          'kotak',   4500,  3400,  40,  12),
    ('Minuman',         NULL,            'Kopi sachet',               'sachet',  1500,  1100,  150, 50),
    ('Minuman',         '8990000000080', 'Susu UHT 200 ml',           'kotak',   6500,  5300,  8,   12),
    ('Minuman',         NULL,            'Minuman isotonik 500 ml',   'botol',   8000,  6300,  20,  6),
    ('Sembako',         NULL,            'Beras 5 kg',                'karung',  78000, 72000, 10,  5),
    ('Sembako',         '8990000000097', 'Gula pasir 1 kg',           'bungkus', 18000, 16200, 3,   10),
    ('Sembako',         '8990000000103', 'Minyak goreng 1 L',         'botol',   21000, 19000, 14,  6),
    ('Sembako',         NULL,            'Telur ayam',                'butir',   2500,  2100,  90,  30),
    ('Sembako',         NULL,            'Tepung terigu 1 kg',        'bungkus', 14000, 12000, 12,  5),
    ('Sembako',         '8990000000110', 'Garam 250 g',               'bungkus', 3000,  2200,  25,  5),
    ('Kebutuhan Rumah', '8990000000127', 'Sabun cuci piring 400 ml',  'botol',   12000, 9800,  9,   4),
    ('Kebutuhan Rumah', NULL,            'Deterjen bubuk 800 g',      'bungkus', 24000, 20500, 6,   4),
    ('Kebutuhan Rumah', '8990000000134', 'Tisu wajah',                'pak',     13000, 10500, 2,   4),
    ('Kebutuhan Rumah', NULL,            'Korek api',                 'pcs',     1000,  700,   60,  20),
    ('Perawatan Diri',  '8990000000141', 'Sabun mandi batang',        'pcs',     4500,  3500,  30,  10),
    ('Perawatan Diri',  NULL,            'Sampo sachet',              'sachet',  1000,  750,   100, 40),
    ('Perawatan Diri',  '8990000000158', 'Pasta gigi 120 g',          'tube',    11000, 9000,  0,   5)
),
baru AS (
    INSERT INTO produk (kategori_id, barcode, nama, satuan, harga_jual, harga_beli, stok, stok_minimum)
    SELECT k.id, d.barcode, d.nama, d.satuan, d.harga_jual, d.harga_beli, d.stok, d.stok_minimum
    FROM data d
    JOIN kategori k ON k.nama = d.nama_kategori
    RETURNING id, stok
)
-- Stok awal dicatat sebagai mutasi, supaya stok = jumlah seluruh mutasi.
INSERT INTO mutasi_stok (produk_id, jenis, jumlah, stok_setelah, pengguna_id, catatan)
SELECT id, 'stok_awal', stok, stok,
       (SELECT id FROM pengguna WHERE peran = 'pemilik' ORDER BY id LIMIT 1),
       'Seed demo'
FROM baru
WHERE stok > 0;

COMMIT;

SELECT 'Seed demo selesai: ' || (SELECT COUNT(*) FROM produk) || ' produk, '
       || (SELECT COUNT(*) FROM kategori) || ' kategori.' AS hasil;
