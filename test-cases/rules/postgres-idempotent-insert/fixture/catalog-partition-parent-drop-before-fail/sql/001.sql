DROP TRIGGER events_stmt_guard ON events;
INSERT INTO events_2026_q1 (id) VALUES (20) ON CONFLICT (id) DO NOTHING;
