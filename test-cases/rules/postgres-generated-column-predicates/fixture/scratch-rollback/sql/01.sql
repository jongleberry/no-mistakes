BEGIN;
CREATE TEMP TABLE scratch (created_at timestamptz);
SELECT id FROM public.events WHERE created_at > now();
SELECT * FROM scratch WHERE created_at > now();
ROLLBACK;
SELECT id FROM public.events WHERE created_at > now();
