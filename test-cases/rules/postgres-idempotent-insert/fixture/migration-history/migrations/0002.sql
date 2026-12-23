INSERT INTO audited (id, note) VALUES (1, 'seed') ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note;
