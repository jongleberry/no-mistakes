DROP TRIGGER events_row_guard ON events;
INSERT INTO events_2026_q1 (id) VALUES (10) ON CONFLICT (id) DO NOTHING;
