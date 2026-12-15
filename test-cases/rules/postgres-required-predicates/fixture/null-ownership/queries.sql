SELECT * FROM public.items AS i(deleted_at, removed) WHERE i."deleted_at" IS NULL;
SELECT * FROM public.items AS i(deleted_at, removed) WHERE i.removed IS NULL;

SELECT * FROM live.items JOIN archive.items USING (id)
WHERE live.items.deleted_at IS NULL;
SELECT * FROM live.items JOIN archive.items USING (id)
WHERE archive.items.deleted_at IS NULL;

SELECT * FROM public.items WHERE FALSE OR deleted_at IS NULL;
SELECT * FROM public.items WHERE deleted_at IS NULL OR NULL;
SELECT * FROM public.items WHERE deleted_at IS NULL OR $1;

SELECT * FROM public.items i JOIN orders o ON o.id = i.id
WHERE deleted_at IS NULL;
SELECT * FROM public.items i JOIN live.items l ON l.id = i.id
WHERE deleted_at IS NULL;
SELECT * FROM public.items i JOIN orders o ON o.id = i.id
WHERE i.deleted_at IS NULL OR deleted_at IS NULL;
SELECT * FROM public.items i JOIN orders o ON o.id = i.id
WHERE i.deleted_at IS NULL AND deleted_at IS NULL;

SELECT * FROM (orders o JOIN (entries i CROSS JOIN extras e) AS j
  ON j.status IS NULL) AS k(id, status, item_status, extra_id);
SELECT * FROM (orders o JOIN (entries i CROSS JOIN extras e) AS j
  ON j.deleted_at IS NULL) AS k(id, status, item_status, extra_id);
SELECT * FROM (orders o JOIN entries i ON i.deleted_at IS NULL)
  AS k(id, status, item_status);

SELECT * FROM orders o JOIN
  ((entries i CROSS JOIN extras e) AS h(archived_at, deleted_at, extra_id)
    CROSS JOIN notes n) AS j ON j.deleted_at IS NULL;

SELECT * FROM (entries CROSS JOIN extras) AS j
WHERE j.deleted_at IS NULL OR deleted_at IS NULL;
SELECT * FROM (entries CROSS JOIN extras) AS j, public.items i
WHERE j.deleted_at IS NULL OR deleted_at IS NULL;

SELECT * FROM orders o JOIN
  ((extras e CROSS JOIN entries i) AS h(renamed_extra_id)
    CROSS JOIN notes n) AS j ON j.deleted_at IS NULL;
SELECT * FROM orders o JOIN
  ((entries i CROSS JOIN extras e) AS h(archived_at)
    CROSS JOIN notes n) AS j ON j.archived_at IS NULL;
SELECT * FROM orders o JOIN
  ((entries i CROSS JOIN extras e) AS h(archived_at)
    CROSS JOIN notes n) AS j ON j.status IS NULL;
