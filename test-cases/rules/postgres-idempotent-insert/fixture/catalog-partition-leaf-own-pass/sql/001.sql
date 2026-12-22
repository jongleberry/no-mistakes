DROP TRIGGER events_row_guard ON events;
DROP TRIGGER events_2026_own_guard ON events_2026;
INSERT INTO events_2026 (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
