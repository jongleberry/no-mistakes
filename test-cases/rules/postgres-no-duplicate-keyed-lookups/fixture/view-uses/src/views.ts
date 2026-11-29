import { query } from "@example/db";

void query(`
  SELECT n.id, v.display_name
  FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id
`);

void query(`
  SELECT n.id, row_to_json(v)
  FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id
`);

void query(`
  SELECT n.id, v.display_name
  FROM notes n LEFT JOIN view_missing v ON v.id = n.owner_id
`);
