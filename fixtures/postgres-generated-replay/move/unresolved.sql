CREATE SCHEMA archive;
CREATE TABLE public.items (id uuid PRIMARY KEY, created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
ALTER TABLE public.items SET SCHEMA archive; ALTER TABLE public.missing SET SCHEMA archive;
SELECT * FROM archive.items WHERE created_at > now();
BEGIN;
ALTER TABLE archive.items SET SCHEMA public;
ALTER TABLE archive.missing SET SCHEMA public;
ROLLBACK;
