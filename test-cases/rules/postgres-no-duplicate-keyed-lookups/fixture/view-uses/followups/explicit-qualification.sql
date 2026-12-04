SELECT v.display_name FROM (VALUES (1)) n(id) JOIN public.listed_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN private.listed_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN private_only v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN private.private_only v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN public."Quoted.View" v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN public.qualified_materialized v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN app.listed_plain v ON v.id = n.id;
