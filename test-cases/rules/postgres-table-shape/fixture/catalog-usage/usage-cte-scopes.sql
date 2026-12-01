WITH shadow AS (SELECT id FROM shadow),
     chain AS (SELECT id FROM shadow)
SELECT chain.* FROM chain JOIN public.shadow AS registered USING (id);
WITH "Shadow" AS (SELECT id FROM retained)
SELECT registered.* FROM public."Shadow" AS registered JOIN "Shadow" USING (id);
WITH RECURSIVE nearest AS (SELECT id FROM starts UNION ALL SELECT id FROM nearest)
SELECT * FROM nearest;
SELECT p.*, EXISTS (SELECT 1 FROM child AS p WHERE row_to_json(p.*) IS NOT NULL)
FROM parent AS p JOIN untouched AS t USING (id);
SELECT * FROM first_source UNION ALL SELECT id FROM second_source;
UPDATE updated AS u SET flag = true FROM update_source AS s WHERE u.id = s.id RETURNING *;
SELECT p.id FROM parent AS p JOIN untouched AS t USING (id) ORDER BY row_to_json(p.*)::text;
