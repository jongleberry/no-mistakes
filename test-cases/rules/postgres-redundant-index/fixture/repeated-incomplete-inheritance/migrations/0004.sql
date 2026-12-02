ALTER TABLE parent DROP COLUMN removed;
ALTER TABLE parent RENAME COLUMN renamed TO new_name;
ALTER TABLE parent DROP COLUMN new_name;
