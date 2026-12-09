CREATE TABLE orders (labels order_label[]);
CREATE TABLE archived_orders AS SELECT labels FROM orders;
CREATE INDEX archive_key ON archived_orders (labels);

CREATE VIEW legacy_view AS SELECT labels FROM orders;
COMMENT ON VIEW legacy_view IS 'Shows labels from current orders.';
ALTER TABLE orders RENAME TO order_items;

CREATE TABLE inherited_orders () INHERITS (shared.orders);

CREATE TABLE named_indexes (id integer);
CREATE INDEX ON named_indexes ((id + 1));
CREATE INDEX badname ON named_indexes (id);

CREATE TABLE local_items (owner_id uuid);
CREATE TABLE remote_refs (external_id text REFERENCES shared.orders);

CREATE TABLE range_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE range_events_default PARTITION OF range_events DEFAULT;
