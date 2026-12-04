SELECT v.display_name FROM (VALUES (1)) n(id) JOIN qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN app.qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN audit.qualified_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN other_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN app.other_plain v ON v.id = n.id;
SELECT v.display_name FROM (VALUES (1)) n(id) JOIN audit.other_plain v ON v.id = n.id;
