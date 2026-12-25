INSERT INTO events_2026_q1 (id) VALUES (10) ON CONFLICT (id) DO NOTHING;
DROP TRIGGER events_stmt_guard ON events;
