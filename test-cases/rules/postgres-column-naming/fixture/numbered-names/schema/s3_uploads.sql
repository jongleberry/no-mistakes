CREATE TABLE s3_uploads (
  id bigint PRIMARY KEY,
  order_id bigint NOT NULL REFERENCES orders (id),
  purchase_id bigint NOT NULL REFERENCES orders (id)
);
