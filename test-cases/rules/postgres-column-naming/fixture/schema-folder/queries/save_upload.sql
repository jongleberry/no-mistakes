INSERT INTO s3_uploads (id, path, created_at) VALUES ($1, $2, now())
ON CONFLICT ON CONSTRAINT s3_uploads_slug_key DO UPDATE SET path = EXCLUDED.path;
