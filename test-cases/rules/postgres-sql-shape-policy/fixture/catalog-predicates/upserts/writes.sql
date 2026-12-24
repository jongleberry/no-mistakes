INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id, item_id = EXCLUDED.item_id;

INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id, item_id = NULL;

INSERT INTO public.events (id, user_id) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING;

INSERT INTO public.users (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET id = EXCLUDED.id;

INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT events_pkey DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO public.events (id, user_id)
SELECT * FROM (VALUES ($1::uuid, $2::uuid)) AS staging (id, user_id)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO public.events (id, user_id)
SELECT $1::uuid, $2::uuid UNION ALL SELECT $3::uuid, $4::uuid
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO public.events (id, user_id, item_id)
SELECT * FROM (VALUES ($1::uuid, $2::uuid, $3::uuid)) AS staging (id, user_id, item_id)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO audit.events (id, auditor_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET auditor_id = EXCLUDED.auditor_id;

INSERT INTO PUBLIC.EVENTS (ID, USER_ID) VALUES ($1, $2)
ON CONFLICT (ID) DO UPDATE SET USER_ID = EXCLUDED.USER_ID;

INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET (user_id, item_id) = (EXCLUDED.user_id, EXCLUDED.item_id);

INSERT INTO public.events (id, user_id) VALUES ($1, $2);
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET meta.user_id = EXCLUDED.user_id;
INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET (user_id, item_id) = (SELECT EXCLUDED.user_id, EXCLUDED.item_id);
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET user_id = events.user_id;
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.item_id;
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET user_id = (EXCLUDED.meta).user_id;
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET user_id = public.events.user_id;

INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET (user_id, item_id) = (EXCLUDED.user_id, EXCLUDED.item_id, EXCLUDED.id);

INSERT INTO audit.events (id, auditor_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET auditor_id = EXCLUDED.auditor_id;

INSERT INTO missing_events (id, user_id) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id;
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT (missing_key) DO UPDATE SET user_id = EXCLUDED.user_id;
INSERT INTO public.events (id, user_id) VALUES ($1, $2)
ON CONFLICT ((lower(user_id::text))) DO UPDATE SET user_id = EXCLUDED.user_id;
INSERT INTO audit.events (id, auditor_id) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT missing_constraint DO UPDATE SET auditor_id = EXCLUDED.auditor_id;
INSERT INTO audit.events (id, auditor_id) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT audit_expression_key DO UPDATE SET auditor_id = EXCLUDED.auditor_id;
INSERT INTO audit.events (id, auditor_id) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT audit_empty_key DO UPDATE SET auditor_id = EXCLUDED.auditor_id;
INSERT INTO events (id, user_id) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT "Events_Case_Key" DO UPDATE SET user_id = EXCLUDED.user_id;
INSERT INTO events (id, user_id) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT Events_Case_Key DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO public.events (id, user_id, meta.user_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET user_id = EXCLUDED.user_id;

INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET (user_id, item_id) = ROW(EXCLUDED.user_id, EXCLUDED.item_id);
INSERT INTO public.events (id, user_id, item_id) VALUES ($1, $2, $3)
ON CONFLICT (id) DO UPDATE SET (user_id, item_id) = ROW(EXCLUDED.user_id, events.item_id);
