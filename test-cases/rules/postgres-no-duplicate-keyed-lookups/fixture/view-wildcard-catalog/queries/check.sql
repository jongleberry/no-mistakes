SELECT display_name, to_jsonb(v)
FROM notes n LEFT JOIN view_wildcard_people v ON v.id = n.owner_id;
