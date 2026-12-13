SELECT id FROM public.events WHERE parent_id = $1 AND ($2::uuid IS NULL OR id > $2);

WITH matching AS (
    SELECT id FROM events WHERE parent_id = $1
)
SELECT id FROM matching;

SELECT id FROM public.events WHERE parent_id = $1 FOR UPDATE;

SELECT id FROM public.events WHERE parent_id = $1 AND id > $2;

SELECT id FROM public.indexed_events WHERE owner_id = $1 ORDER BY id DESC LIMIT 20;
SELECT id FROM public.indexed_events WHERE owner_id = $1;
