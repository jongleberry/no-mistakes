SET search_path = app_diff, pg_catalog;

ALTER TABLE orders
  ADD CONSTRAINT orders_account_fk
  FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE;

ALTER TABLE orders
  ADD CONSTRAINT orders_total_check
  CHECK (total_cents >= 0) NOT VALID;

ALTER TABLE orders VALIDATE CONSTRAINT orders_total_check;

CREATE INDEX orders_account_created_idx ON orders (account_id, total_cents DESC);
CREATE UNIQUE INDEX orders_active_unique_idx ON orders (account_id, status) WHERE (shipped_at IS NULL);
CREATE INDEX orders_expr_idx ON orders (lower(status));
