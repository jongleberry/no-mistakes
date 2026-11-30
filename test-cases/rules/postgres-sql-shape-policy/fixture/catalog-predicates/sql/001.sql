SELECT id FROM public.events AS e WHERE e.user_id = $1 OR $1 = e.item_id;
SELECT id FROM public.events AS e WHERE e.user_id = $1 OR e.item_id = $2;
SELECT id FROM public.events WHERE user_id = $1 OR reviewer_id = $1;
SELECT id FROM public.events WHERE (user_id IS NULL OR item_id = $1) AND id = $2;
SELECT id FROM public.events WHERE item_id IS NULL OR user_id = $1;
WITH events AS (SELECT null::uuid AS id, null::uuid AS user_id)
SELECT id FROM events WHERE user_id IS NULL OR id = $1;
SELECT i.id FROM public.items AS i LEFT JOIN public.events AS e ON e.item_id = i.id
WHERE e.user_id IS NULL OR e.reviewer_id = $1;
SELECT label FROM public.labels WHERE label IS NULL OR label = $1;
SELECT short_label FROM public.labels WHERE short_label IS NULL OR short_label = $1;
SELECT label FROM public.inherited_labels WHERE label IS NULL OR label = $1;
SELECT amount FROM public.labels WHERE amount IS NULL OR amount = $1;
SELECT recorded_at FROM public.labels WHERE recorded_at IS NULL OR recorded_at = $1;
SELECT id FROM inherited_events WHERE user_id = $1 OR item_id = $1;
SELECT address FROM labels WHERE address IS NULL OR address = $1;
SELECT network FROM labels WHERE network IS NULL OR network = $1;
SELECT "Code" FROM public."QuotedRows" WHERE "Code" IS NULL OR "Code" = $1;
SELECT id FROM absent_events WHERE user_id = $1 OR item_id = $1;
SELECT domain_code FROM labels WHERE domain_code IS NULL OR domain_code = $1;
SELECT id FROM unknown_inheritance_events WHERE user_id = $1 OR item_id = $1;
SELECT id FROM events WHERE missing_column IS NULL OR item_id = $1;
SELECT id FROM absent_events WHERE user_id IS NULL OR item_id = $1;
SELECT id FROM unknown_inheritance_events WHERE user_id IS NULL OR item_id = $1;
SELECT id FROM events WHERE id = $1 OR item_id = $1;
SELECT id FROM ambiguous_events WHERE user_id = $1 OR item_id = $1;
SELECT legacy_code FROM labels WHERE legacy_code IS NULL OR legacy_code = $1;
SELECT id FROM text_events WHERE user_id = $1::text OR $1 = item_id;
SELECT id FROM text_events WHERE user_id = $1 OR CAST($1 AS varchar(3)) = item_id;
