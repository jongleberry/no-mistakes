-- no-mistakes-disable-file postgres-conflict-ordering: legacy conflict target
INSERT INTO events (period, payload, account_id, created_at)
VALUES (2026, '{"accountId":"c95248da-139a-43ba-a057-1baefb4fc27c"}'::jsonb, $1, now());

INSERT INTO events (period, payload, created_at)
VALUES (2026, '{"accountId":"c95248da-139a-43ba-a057-1baefb4fc27c"}'::jsonb, now());

INSERT INTO accounts (id, email) VALUES ($1, $2) ON CONFLICT (email) DO NOTHING;
