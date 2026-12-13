SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1 OR status IS NULL OR status = $2;
