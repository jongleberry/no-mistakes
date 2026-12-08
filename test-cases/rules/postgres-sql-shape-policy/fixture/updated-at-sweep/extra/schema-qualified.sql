SELECT id FROM orders WHERE public.orders.updated_at > $1 LIMIT $2;
SELECT id FROM orders WHERE other.orders.updated_at > $1 LIMIT $2;
SELECT o.updated_at FROM orders AS o(updated_at, actual_time) WHERE o.updated_at > $1 LIMIT $2;
