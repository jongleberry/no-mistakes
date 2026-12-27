SET LOCAL search_path TO app;
CREATE INDEX items_c ON items (code);
CREATE INDEX items_id ON items (id);
COMMIT;
CREATE INDEX items_d ON items (code);
