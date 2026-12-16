BEGIN;
ALTER TABLE public.events ADD COLUMN id uuid DEFAULT gen_random_uuid() PRIMARY KEY;
ALTER TABLE public.events ADD COLUMN created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED;
SELECT id FROM public.events WHERE created_at > now();
ROLLBACK;
ALTER TABLE public.events ADD COLUMN created_at timestamptz;
SELECT created_at FROM public.events WHERE created_at > now();
