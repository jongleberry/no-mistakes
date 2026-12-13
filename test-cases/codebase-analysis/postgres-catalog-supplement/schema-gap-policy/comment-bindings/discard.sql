COMMENT ON TABLE pg_temp.items IS 'temporary';
DISCARD TEMP;
DROP TABLE IF EXISTS pg_temp.items CASCADE;
