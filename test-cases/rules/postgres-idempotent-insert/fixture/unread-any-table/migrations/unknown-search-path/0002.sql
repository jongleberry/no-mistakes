SELECT set_config('search_path', current_setting('app.schema'), false);
ALTER TABLE items SET TABLESPACE fast;
