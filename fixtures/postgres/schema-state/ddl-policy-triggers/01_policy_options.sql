CREATE TABLE records (id integer, current_score integer, can_write boolean);
ALTER TABLE records ENABLE ROW LEVEL SECURITY;
CREATE POLICY editable ON records AS RESTRICTIVE FOR UPDATE TO PUBLIC
USING (current_score >= 0) WITH CHECK (can_write);
COMMENT ON POLICY editable ON records IS 'Policy follows the renamed field';
ALTER POLICY editable ON records TO CURRENT_USER
USING (current_score > 0) WITH CHECK (can_write IS TRUE);
ALTER POLICY editable ON records RENAME TO edit_allowed;
ALTER TABLE records RENAME COLUMN current_score TO "Current score";
ALTER POLICY edit_allowed ON records TO PUBLIC;
CREATE POLICY insert_allowed ON records FOR INSERT WITH CHECK (id > 0);
CREATE POLICY delete_allowed ON records FOR DELETE USING (id > 0);
