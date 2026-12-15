BEGIN;
ALTER TABLE public.reused RENAME COLUMN active TO enabled;
ALTER TABLE public.reused RENAME COLUMN total TO amount;
SELECT COUNT(enabled) FROM public.reused;
SELECT COUNT(amount) FROM public.reused;
COMMIT;
