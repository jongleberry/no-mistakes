INSERT INTO quiet_items (id, label) VALUES (;
INSERT INTO quiet_items (id, label) VALUES (1, 'valid-sibling');
INSERT INTO quiet_items (id, label) VALUES (2, 'safe-sibling') ON CONFLICT (id) DO NOTHING;
