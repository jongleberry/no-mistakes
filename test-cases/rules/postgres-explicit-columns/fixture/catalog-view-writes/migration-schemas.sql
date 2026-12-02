ALTER TABLE scope_items ADD COLUMN generated_note integer;
UPDATE audit.scope_items SET generated_note = 7 WHERE id = 1;
UPDATE public.scope_items SET generated_note = 7 WHERE id = 1;
