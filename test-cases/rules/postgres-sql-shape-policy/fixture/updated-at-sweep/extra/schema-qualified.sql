SELECT id FROM orders WHERE public.orders.updated_at > $1 LIMIT $2;
SELECT id FROM orders WHERE other.orders.updated_at > $1 LIMIT $2;
