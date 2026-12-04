SELECT (SELECT to_jsonb(view_people.*) FROM view_people
        WHERE view_people.id = app.view_people.k)
FROM app.view_people;
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
        WHERE view_people.id = public.view_people.id)
FROM public.view_people;

SELECT (
    SELECT to_jsonb(view_people.*)
    FROM view_people
    WHERE id = 1 AND view_people.id = app.view_people.k
)
FROM app.view_people;

SELECT (
    SELECT to_jsonb(view_people.*)
    FROM view_people
    WHERE id = 1
)
FROM app.view_people;
