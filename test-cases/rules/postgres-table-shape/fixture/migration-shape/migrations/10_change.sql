ALTER TABLE "order" DROP COLUMN dropped_labels;
ALTER TABLE "order" ADD COLUMN tags text[];
ALTER TABLE "order" ADD CONSTRAINT order_pk PRIMARY KEY (id);

CREATE INDEX order_tags ON "order" USING gin (tags);

CREATE TABLE purchase_records (
  is_active boolean NOT NULL,
  retry_count integer CHECK (retry_count >= 0),
  status order_kind,
  quantity integer
);

COMMENT ON TABLE purchase_records IS 'One row per confirmed purchase.';
