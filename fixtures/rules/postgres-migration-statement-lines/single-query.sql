INSERT INTO reports (id, title) VALUES ($1, lower('Draft'))
ON CONFLICT (id) DO UPDATE SET title = excluded.title;
