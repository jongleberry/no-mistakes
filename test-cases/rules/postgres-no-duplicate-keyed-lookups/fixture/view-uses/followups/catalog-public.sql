SELECT v.display_name FROM (VALUES (1)) n(id) JOIN qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN public.qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN audit.qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN listed_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN public.listed_plain v ON v.id = n.id;
