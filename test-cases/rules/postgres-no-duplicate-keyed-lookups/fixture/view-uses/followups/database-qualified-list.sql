SELECT v.display_name
FROM appdb.public.view_people v
JOIN (VALUES (1)) p(id) ON p.id = v.id;

SELECT to_jsonb(appdb.public.view_people.*)
FROM appdb.public.view_people
CROSS JOIN (VALUES (1)) p(id)
WHERE appdb.public.view_people.id = 1;

SELECT v.display_name
FROM public.view_people v
JOIN (VALUES (1)) p(id) ON p.id = v.id;
