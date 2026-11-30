MERGE INTO accounts AS target USING incoming_accounts AS source ON target.id = source.id
WHEN MATCHED AND source.archived THEN DELETE
WHEN MATCHED AND source.name IS NOT NULL THEN UPDATE SET name = source.name
WHEN MATCHED THEN DO NOTHING
WHEN NOT MATCHED THEN INSERT (id, name) VALUES (source.id, source.name);
MERGE INTO accounts AS target USING incoming_accounts AS source ON target.id = source.id
WHEN MATCHED THEN UPDATE SET *;
