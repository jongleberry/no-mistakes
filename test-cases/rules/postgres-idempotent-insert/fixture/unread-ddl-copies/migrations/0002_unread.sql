ALTER TYPE mood RENAME TO feeling;
ALTER TABLE prices ALTER COLUMN note SET EXPRESSION AS (upper(title));
ALTER TABLE metrics ALTER COLUMN note SET EXPRESSION AS (upper(title));
