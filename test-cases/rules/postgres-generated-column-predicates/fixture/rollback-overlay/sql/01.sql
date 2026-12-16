SELECT id FROM public.events WHERE created_at > now();
BEGIN;
ALTER TABLE public.accounts ADD COLUMN audit_note text;
SELECT id FROM public.events WHERE created_at > now();
SELECT audit_note FROM public.accounts WHERE audit_note IS NOT NULL;
ROLLBACK;
SELECT id FROM public.events WHERE created_at > now();
