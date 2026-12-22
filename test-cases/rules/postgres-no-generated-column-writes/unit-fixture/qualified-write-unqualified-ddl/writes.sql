UPDATE items SET created_at = now();
UPDATE public.items SET created_at = now();
UPDATE missing.items SET created_at = now();
UPDATE public.items SET note = 'ok';
UPDATE pg_temp.items SET created_at = now();
UPDATE catalog_items SET created_at = now();
UPDATE public.catalog_items SET created_at = now();
UPDATE missing.catalog_items SET created_at = now();
