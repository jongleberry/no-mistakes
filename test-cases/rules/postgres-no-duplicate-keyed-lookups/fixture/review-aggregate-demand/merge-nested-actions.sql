MERGE INTO notes n USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET payload = (SELECT to_jsonb(v.*))
WHEN NOT MATCHED THEN INSERT (owner_id, payload) VALUES (1, '{}'::jsonb);

MERGE INTO notes n USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET payload = (SELECT to_jsonb(v.*))
WHEN NOT MATCHED THEN INSERT (owner_id, payload) VALUES (1, (SELECT to_jsonb(v.*)));

MERGE INTO notes n USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET payload = '{}'::jsonb
WHEN NOT MATCHED THEN INSERT (owner_id, payload) VALUES (1, '{}'::jsonb)
RETURNING (SELECT to_jsonb(v.*));

MERGE INTO notes n USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET payload = '{}'::jsonb
WHEN NOT MATCHED BY SOURCE THEN UPDATE SET payload = NULL
RETURNING (SELECT to_jsonb(v.*));

MERGE INTO notes n USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET payload = (SELECT to_jsonb(v.*))
WHEN NOT MATCHED THEN INSERT (owner_id, payload)
VALUES (1, (SELECT to_jsonb(person.*) FROM view_people person WHERE person.id = 1));
