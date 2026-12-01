CREATE MATERIALIZED VIEW order_totals AS SELECT 'x'::text AS v, 1 AS amount;
CREATE INDEX order_totals_id_idx ON order_totals (v);
CREATE INDEX order_totals_id_amount_idx ON order_totals (v COLLATE "C", amount);
CREATE INDEX expression_idx ON order_totals ((length(v)));
CREATE INDEX operator_class_idx ON order_totals (v text_pattern_ops);
