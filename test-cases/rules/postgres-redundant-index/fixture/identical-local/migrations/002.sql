SET LOCAL search_path TO app;
CREATE INDEX items_b ON items (code);
CREATE INDEX in_app_id ON in_app (id);
COMMIT;
CREATE INDEX items_c ON items (code);
