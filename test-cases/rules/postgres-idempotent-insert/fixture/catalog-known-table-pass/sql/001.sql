INSERT INTO known_items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
INSERT INTO public.known_items (id) VALUES (2) ON CONFLICT (id) DO NOTHING;
