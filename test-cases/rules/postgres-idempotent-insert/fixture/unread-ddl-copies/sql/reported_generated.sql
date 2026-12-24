INSERT INTO labels_archive (id, title) VALUES ($1, $2) ON CONFLICT (slug) DO UPDATE SET title = EXCLUDED.title;
INSERT INTO urgent_labels (id, title) VALUES ($1, $2) ON CONFLICT (slug) DO UPDATE SET title = EXCLUDED.title;
