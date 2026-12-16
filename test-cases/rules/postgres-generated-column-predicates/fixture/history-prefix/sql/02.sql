CREATE TABLE public.events (id uuid PRIMARY KEY, created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
SELECT id FROM public.events WHERE created_at > now();
SELECT id FROM public.events WHERE id = $1;
