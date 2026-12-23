INSERT INTO deletions (shop_id, ref, files) VALUES ($1, $2, $3)
ON CONFLICT (shop_id, ref) DO UPDATE SET files = true
WHERE NOT deletions.files AND excluded.files;
