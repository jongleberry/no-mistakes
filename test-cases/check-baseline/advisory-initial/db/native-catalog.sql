SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1 LIMIT 5; SELECT 42;
