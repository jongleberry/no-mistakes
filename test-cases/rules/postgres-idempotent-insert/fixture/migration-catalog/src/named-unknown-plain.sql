INSERT INTO deletions (shop_id, ref, files) VALUES ('a', 'b', true)
ON CONFLICT ON CONSTRAINT d_other DO UPDATE SET files = EXCLUDED.files;
