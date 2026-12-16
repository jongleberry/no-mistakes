CREATE TABLE public.items (id uuid PRIMARY KEY, created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
ALTER TABLE public.items SET SCHEMA archive;
SELECT id FROM archive.items WHERE created_at > now();
UPDATE archive.items SET created_at = now();
SELECT id FROM public.items WHERE created_at > now();
UPDATE archive.items SET id = $1;
