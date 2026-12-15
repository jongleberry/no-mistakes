SELECT i.id FROM items i LEFT JOIN logs l USING (deleted_at) WHERE deleted_at IS NULL;
SELECT * FROM items WHERE public.items.deleted_at IS NULL;
SELECT i.id FROM items i FULL JOIN logs l USING (deleted_at) WHERE deleted_at IS NULL;
SELECT i.id FROM items i LEFT JOIN logs l USING (deleted_at), logs other WHERE deleted_at IS NULL;
SELECT * FROM items WHERE archive.items.deleted_at IS NULL;
SELECT i.id FROM items i JOIN logs l USING (deleted_at) WHERE deleted_at IS NULL;
SELECT i.id FROM items i LEFT JOIN logs l USING (deleted_at) WHERE l.deleted_at IS NULL;
SELECT * FROM items JOIN logs l ON l.id = items.id WHERE public.items.deleted_at IS NULL;
