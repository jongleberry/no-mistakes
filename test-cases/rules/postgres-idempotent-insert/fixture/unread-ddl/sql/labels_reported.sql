INSERT INTO labels (id, name) VALUES ($1, $2) ON CONFLICT (slug) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO labels (id, color) VALUES ($1, $2) ON CONFLICT ON CONSTRAINT labels_slug_key DO UPDATE SET color = EXCLUDED.color;
