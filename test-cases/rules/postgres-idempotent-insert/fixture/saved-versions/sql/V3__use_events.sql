-- events is created in V10
INSERT INTO events (id, a) VALUES (1, 2)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
