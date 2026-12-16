CREATE TABLE public.t (id uuid PRIMARY KEY, g timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
SELECT id FROM public.t WHERE g > now();
SELECT id FROM public.t WHERE id = $1;
