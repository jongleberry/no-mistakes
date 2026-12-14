CREATE TABLE switches (active integer, stable boolean);
SELECT COUNT(active), COUNT(stable) FROM switches;
ALTER TABLE switches ALTER COLUMN active TYPE boolean USING active <> 0;
SELECT COUNT(active) FROM switches;
