SELECT set_config('search_path', 'public' || '', false);
COMMENT ON COLUMN items.id IS 'identifier';
