CREATE TABLE IF NOT EXISTS pg_temp.session_items (id int);
ALTER TABLE IF EXISTS absent_items DROP COLUMN IF EXISTS id;
CREATE TABLE first_schema.shared_items (id int);
CREATE TABLE second_schema.shared_items (id int);
ALTER TABLE IF EXISTS shared_items DROP COLUMN IF EXISTS id;
ALTER TABLE app.items ADD COLUMN IF NOT EXISTS g int;
ALTER TABLE app.items ADD COLUMN IF NOT EXISTS g int;
ALTER TABLE items ADD COLUMN IF NOT EXISTS g int;
