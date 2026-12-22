CREATE TABLE summary_items AS
SELECT id, label FROM source_items;

INSERT INTO summary_items (id, label)
VALUES (1, 'alpha')
ON CONFLICT (id) DO NOTHING;
