SELECT * FROM public.items AS i(deleted_at, removed) WHERE i."deleted_at" IS NULL;
SELECT * FROM public.items AS i(deleted_at, removed) WHERE i.removed IS NULL;

SELECT * FROM live.items JOIN archive.items USING (id)
WHERE live.items.deleted_at IS NULL;
SELECT * FROM live.items JOIN archive.items USING (id)
WHERE archive.items.deleted_at IS NULL;

SELECT * FROM public.items WHERE FALSE OR deleted_at IS NULL;
SELECT * FROM public.items WHERE deleted_at IS NULL OR NULL;
SELECT * FROM public.items WHERE deleted_at IS NULL OR $1;
