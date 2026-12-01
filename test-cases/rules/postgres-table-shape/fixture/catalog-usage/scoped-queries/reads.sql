UPDATE secondary_items SET write_only = 'set' WHERE id = 1;
WITH retired_shadow AS (SELECT id FROM primary_items)
SELECT p.*, c.id
FROM primary_items AS p
JOIN secondary_items AS s ON s.id = p.id
JOIN retired_shadow AS c ON c.id = p.id;
COPY public.named_import (loaded) FROM '/tmp/catalog-usage.csv';
COPY public.whole_import FROM STDIN;
imported
\.
INSERT INTO events (event_note) VALUES ('written');
SELECT * FROM events_2026;
