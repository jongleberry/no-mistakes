SELECT id FROM items UNION SELECT id FROM notes;
SELECT i.id FROM items i, notes n;
SELECT id FROM items;
SELECT i.id FROM items i CROSS JOIN notes n;
SELECT i.id FROM items i JOIN notes n ON i.id = n.id;
SELECT 1 FROM items NATURAL LEFT JOIN notes;
