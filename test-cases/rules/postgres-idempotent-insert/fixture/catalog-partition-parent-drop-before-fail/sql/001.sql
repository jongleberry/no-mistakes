DROP TRIGGER events_stmt_guard ON events;
INSERT INTO events_2026 (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
