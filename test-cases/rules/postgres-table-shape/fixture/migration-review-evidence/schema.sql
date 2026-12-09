CREATE TABLE orders (labels order_label[]);
CREATE TABLE archived_orders AS SELECT labels FROM orders;
CREATE INDEX archive_key ON archived_orders (labels);

CREATE VIEW legacy_view AS SELECT labels FROM orders;
COMMENT ON VIEW legacy_view IS 'Shows labels from current orders.';
ALTER TABLE orders RENAME TO order_items;

CREATE TABLE inherited_orders () INHERITS (shared.orders);
