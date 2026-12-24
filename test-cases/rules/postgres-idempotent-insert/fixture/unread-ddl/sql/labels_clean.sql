INSERT INTO labels (id, color) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET color = EXCLUDED.color;
