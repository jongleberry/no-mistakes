INSERT INTO missing_items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
INSERT INTO known_items_view (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
INSERT INTO other_schema.known_items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
