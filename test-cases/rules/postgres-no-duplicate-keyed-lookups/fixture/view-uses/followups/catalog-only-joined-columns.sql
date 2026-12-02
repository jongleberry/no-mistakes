SELECT j.id
FROM (no_alias_columns NATURAL JOIN right_peer CROSS JOIN view_ids) j;
