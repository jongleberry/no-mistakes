SET search_path TO public, "$user";
COMMENT ON TABLE items IS 'inventory';
COMMENT ON COLUMN items.id IS 'identifier';
