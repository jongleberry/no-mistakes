SELECT * FROM pg_catalog.generate_series(1, 2) WITH ORDINALITY AS g(series, position);
SELECT * FROM pg_catalog.generate_subscripts(ARRAY[1], 1) AS subscript;
SELECT * FROM pg_catalog.json_array_elements('[1]');
SELECT * FROM pg_catalog.jsonb_path_query('[1]', '$[*]') AS element;
SELECT * FROM pg_catalog.string_to_table('a,b', ',') AS part;
SELECT * FROM pg_catalog.unnest(ARRAY[1]) WITH ORDINALITY AS u(field);
SELECT * FROM generate_series(1);
SELECT * FROM unnest(ARRAY[1], ARRAY[2]);
