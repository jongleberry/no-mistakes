-- Each statement writes the same document, so each one has the same finding.
UPDATE events SET (kind, payload) = ($1, jsonb_build_object('accountId', $2)) WHERE id = $3;
UPDATE events SET (kind, payload) = ROW($1, jsonb_build_object('accountId', $2)) WHERE id = $3;
UPDATE events SET (payload) = ROW(jsonb_build_object('accountId', $1)) WHERE id = $2;
UPDATE events SET (kind, payload) = (SELECT $1, jsonb_build_object('accountId', $2)) WHERE id = $3;
INSERT INTO events (id, kind) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET (kind, payload) = ($2, jsonb_build_object('accountId', $3));
INSERT INTO events (id, kind) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET (kind, payload) = ROW($2, jsonb_build_object('accountId', $3));
INSERT INTO events (id, kind) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET (kind, payload) = (SELECT $2, jsonb_build_object('accountId', $3));
-- The width of `s.*` is unknown, so the document has no known column.
UPDATE events SET (id, kind, payload) = ROW(s.*, jsonb_build_object('accountId', $1)) FROM staged_events s;
