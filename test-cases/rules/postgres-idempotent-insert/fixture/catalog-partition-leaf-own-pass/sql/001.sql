DROP TRIGGER events_row_guard ON events;
DROP TRIGGER events_2026_q1_own_guard ON events_2026_q1;
INSERT INTO events_2026_q1 (id) VALUES (10) ON CONFLICT (id) DO NOTHING;
