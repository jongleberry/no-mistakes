CREATE TEMP TABLE audited (id int PRIMARY KEY, note text);
INSERT INTO audited (id, note) VALUES (1, $1) ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note;
