CREATE TABLE public.t (id uuid PRIMARY KEY, g timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
CREATE TABLE public.r (id uuid PRIMARY KEY, g timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
CREATE TABLE public.d (id uuid PRIMARY KEY, g timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
SELECT id FROM public.t WHERE g > now();
SELECT id FROM public.r WHERE g > now();
SELECT id FROM public.d WHERE g > now();
SELECT id FROM public.t WHERE id = $1;
UPDATE public.t SET g = now();
