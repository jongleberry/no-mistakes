CREATE TABLE options (ok boolean);
CREATE TABLE renamed (old_score integer);
CREATE TABLE reduced (extra integer, id integer);
CREATE POLICY rename_query ON renamed FOR SELECT USING (true);
ALTER POLICY rename_query ON renamed USING (EXISTS (SELECT 1 FROM options WHERE ok));
CREATE POLICY drop_query ON reduced FOR INSERT
WITH CHECK (EXISTS (SELECT 1 FROM options WHERE ok));
CREATE POLICY drop_simple ON reduced FOR SELECT USING (extra > 0);
ALTER TABLE renamed RENAME COLUMN old_score TO new_score;
ALTER TABLE reduced DROP COLUMN extra CASCADE;
