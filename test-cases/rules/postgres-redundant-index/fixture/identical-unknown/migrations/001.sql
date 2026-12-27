CREATE TABLE items (code int);
CREATE INDEX public_a ON items (code);
SET search_path TO app;
CREATE TABLE items (code int);
CREATE INDEX app_a ON items (code);
SELECT set_config('search_path', current_setting('app.target'), false);
