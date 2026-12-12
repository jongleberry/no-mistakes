CREATE TABLE account_archive (LIKE legacy_archive_template INCLUDING ALL);
ALTER TABLE account_archive ADD COLUMN "BadName" text;
