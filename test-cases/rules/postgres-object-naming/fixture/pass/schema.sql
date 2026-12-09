CREATE TABLE order_line_items (
  order_id bigint
);

CREATE INDEX idx_order_line_items__order_id ON order_line_items (order_id);
