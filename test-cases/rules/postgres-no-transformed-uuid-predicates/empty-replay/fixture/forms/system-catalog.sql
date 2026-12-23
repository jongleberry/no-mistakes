SELECT 1 FROM pg_stat_activity WHERE datname::text = $1;
SELECT 1 FROM information_schema.columns AS c WHERE c.table_name::text = $1;
