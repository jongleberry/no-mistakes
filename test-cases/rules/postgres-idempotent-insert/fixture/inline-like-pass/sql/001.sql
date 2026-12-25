CREATE TABLE items_copy (LIKE base_items INCLUDING ALL);

INSERT INTO items_copy (id, label)
VALUES (1, 'alpha')
ON CONFLICT (id) DO NOTHING;
