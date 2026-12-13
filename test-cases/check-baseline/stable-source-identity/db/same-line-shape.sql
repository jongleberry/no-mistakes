SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1; SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $2;
