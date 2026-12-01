UPDATE targets SET written_key = 1 FROM left_rows JOIN right_rows USING (update_join_key);
DELETE FROM targets USING left_rows JOIN right_rows USING (delete_join_key);
SELECT id AS output_alias FROM targets ORDER BY output_alias;
SELECT id AS output_alias FROM targets ORDER BY output_alias + 1;
SELECT id AS shadowed FROM targets ORDER BY targets.shadowed;
SELECT make_value(label_name => id) FROM targets;
