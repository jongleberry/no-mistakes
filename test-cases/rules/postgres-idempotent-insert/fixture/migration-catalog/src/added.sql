CREATE TABLE added (id int PRIMARY KEY, note text);
INSERT INTO added (id, note) VALUES (1, $1) ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note;
