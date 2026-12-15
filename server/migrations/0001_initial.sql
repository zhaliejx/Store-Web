PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS products (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  price_minor INTEGER NOT NULL CHECK(price_minor > 0),
  currency TEXT NOT NULL DEFAULT 'PHP',
  category TEXT NOT NULL DEFAULT 'Items',
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS orders (
  id TEXT PRIMARY KEY,
  status TEXT NOT NULL DEFAULT 'pending',
  payment_method TEXT NOT NULL,
  provider_reference TEXT,
  checkout_url TEXT,
  total_minor INTEGER NOT NULL,
  currency TEXT NOT NULL DEFAULT 'PHP',
  items_json TEXT NOT NULL,
  player_name TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  paid_at TEXT,
  delivered_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_orders_status ON orders(status);
CREATE INDEX IF NOT EXISTS idx_orders_provider_reference ON orders(provider_reference);
