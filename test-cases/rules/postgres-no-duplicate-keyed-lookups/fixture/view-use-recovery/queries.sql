UPDATE notes n SET display_name = v.display_name
FROM incomplete_view v WHERE v.id = n.owner_id TRAILING GARBAGE;

SELECT v.display_name
FROM notes n JOIN complete_view v ON v.id = n.owner_id;
