ALTER TABLE signals ALTER COLUMN active TYPE boolean USING active <> 0;
ALTER TABLE signals ALTER COLUMN hidden TYPE integer USING hidden::integer;
