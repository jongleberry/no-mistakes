SET LOCAL search_path TO app;
ROLLBACK;
CREATE INDEX items_d ON items (code);
