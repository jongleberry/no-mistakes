SELECT * FROM items CROSS JOIN archive.items WHERE archive.items.deleted_at IS NULL;
SELECT * FROM items WHERE public.items.deleted_at IS NULL;
SELECT * FROM items i JOIN items j ON i.id = j.id WHERE j.deleted_at IS NULL;
