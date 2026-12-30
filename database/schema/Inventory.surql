-- Orbe · Inventory schema (Phase 1 stub)
-- Loaded via: surreal import --ns orbe --db inventory < Inventory.surql
-- Phase 2 wires the gate adapter (`gate::Surreal`) which applies this at startup
-- (or migrations apply it manually; idempotent because of IF NOT EXISTS semantics on DEFINE).

-- ─── products ─────────────────────────────────────────────────────────────
DEFINE TABLE IF NOT EXISTS product SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS sku        ON TABLE product TYPE string     ASSERT $value != NONE AND string::len($value) > 0;
DEFINE FIELD IF NOT EXISTS name       ON TABLE product TYPE string     ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS category   ON TABLE product TYPE option<record<category>>;
DEFINE FIELD IF NOT EXISTS supplier   ON TABLE product TYPE option<record<supplier>>;
DEFINE FIELD IF NOT EXISTS price      ON TABLE product TYPE int         ASSERT $value >= 0;
DEFINE FIELD IF NOT EXISTS stock      ON TABLE product TYPE int         DEFAULT 0 ASSERT $value >= 0;
DEFINE FIELD IF NOT EXISTS min_stock  ON TABLE product TYPE int         DEFAULT 0 ASSERT $value >= 0;
DEFINE FIELD IF NOT EXISTS created_at ON TABLE product TYPE datetime   DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_at ON TABLE product TYPE datetime   DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS product_sku ON TABLE product COLUMNS sku UNIQUE;

-- ─── categories ───────────────────────────────────────────────────────────
DEFINE TABLE IF NOT EXISTS category SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS slug ON TABLE category TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS name ON TABLE category TYPE string ASSERT $value != NONE;
DEFINE INDEX IF NOT EXISTS category_slug ON TABLE category COLUMNS slug UNIQUE;

-- ─── suppliers ────────────────────────────────────────────────────────────
DEFINE TABLE IF NOT EXISTS supplier SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS nit  ON TABLE supplier TYPE option<string>;
DEFINE FIELD IF NOT EXISTS name ON TABLE supplier TYPE string ASSERT $value != NONE;
DEFINE INDEX IF NOT EXISTS supplier_nit ON TABLE supplier COLUMNS nit UNIQUE;

-- ─── stock movements ──────────────────────────────────────────────────────
DEFINE TABLE IF NOT EXISTS stock_movement SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS product  ON TABLE stock_movement TYPE record<product> ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS delta    ON TABLE stock_movement TYPE int        ASSERT $value != 0;
DEFINE FIELD IF NOT EXISTS kind_str ON TABLE stock_movement TYPE string     ASSERT $value IN ["in", "out", "adjust"];
DEFINE FIELD IF NOT EXISTS reason   ON TABLE stock_movement TYPE string     ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS at       ON TABLE stock_movement TYPE datetime   DEFAULT time::now();

-- ─── product images: optimized thumb + XL (≤1MB) + original copy for zoom ──
DEFINE TABLE IF NOT EXISTS product_image SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS thumb          ON TABLE product_image TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS xl             ON TABLE product_image TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS original       ON TABLE product_image TYPE option<string>;
DEFINE FIELD IF NOT EXISTS mime_original  ON TABLE product_image TYPE option<string>;
DEFINE FIELD IF NOT EXISTS thumb_bytes    ON TABLE product_image TYPE int DEFAULT 0;
DEFINE FIELD IF NOT EXISTS xl_bytes       ON TABLE product_image TYPE int DEFAULT 0;
DEFINE FIELD IF NOT EXISTS original_bytes ON TABLE product_image TYPE int DEFAULT 0;
DEFINE FIELD IF NOT EXISTS at             ON TABLE product_image TYPE datetime DEFAULT time::now();

-- ─── harness: receipts (idempotency + undo, JSON payload) ─────────────────
DEFINE TABLE IF NOT EXISTS receipt SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS idem_key ON TABLE receipt TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS data     ON TABLE receipt TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS at       ON TABLE receipt TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS receipt_idem_key ON TABLE receipt COLUMNS idem_key UNIQUE;

-- ─── harness: audit trail (JSON payload) ──────────────────────────────────
DEFINE TABLE IF NOT EXISTS audit SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS entry ON TABLE audit TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS at    ON TABLE audit TYPE datetime DEFAULT time::now();

-- ─── harness: tasks (JSON payload, key = task id) ─────────────────────────
DEFINE TABLE IF NOT EXISTS task SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS data ON TABLE task TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS at   ON TABLE task TYPE datetime DEFAULT time::now();

-- ─── home: decision packages + decision memory (JSON payload) ─────────────
DEFINE TABLE IF NOT EXISTS package SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS data ON TABLE package TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS at   ON TABLE package TYPE datetime DEFAULT time::now();

DEFINE TABLE IF NOT EXISTS decision SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS data ON TABLE decision TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS at   ON TABLE decision TYPE datetime DEFAULT time::now();

-- ─── harness: leases (one writer per resource, epoch-ms expiry) ───────────
DEFINE TABLE IF NOT EXISTS lease SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS resource   ON TABLE lease TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS holder     ON TABLE lease TYPE string ASSERT $value != NONE;
DEFINE FIELD IF NOT EXISTS task_id    ON TABLE lease TYPE option<string>;
DEFINE FIELD IF NOT EXISTS expires_ms ON TABLE lease TYPE int ASSERT $value > 0;
DEFINE INDEX IF NOT EXISTS lease_resource ON TABLE lease COLUMNS resource UNIQUE;
