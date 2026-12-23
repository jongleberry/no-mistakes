SELECT a FROM jobs AS j (a, updated_at) WHERE updated_at < $1 ORDER BY updated_at LIMIT 10;
