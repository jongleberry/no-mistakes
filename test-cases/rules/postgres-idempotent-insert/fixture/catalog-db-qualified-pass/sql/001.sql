INSERT INTO app_db.public.known_items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
