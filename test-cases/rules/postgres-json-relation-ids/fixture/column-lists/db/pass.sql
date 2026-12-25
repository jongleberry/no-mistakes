-- The same SET list writes the foreign key, in the row or beside it.
UPDATE events SET (account_id, payload) = ROW($1, jsonb_build_object('accountId', $1)) WHERE id = $2;
UPDATE events SET account_id = $1, (kind, payload) = ROW($2, jsonb_build_object('accountId', $1)) WHERE id = $3;
UPDATE events SET (account_id, payload) = (SELECT $1, jsonb_build_object('accountId', $1)) WHERE id = $2;
UPDATE events SET account_id = $1, (kind, payload) = (SELECT $2, jsonb_build_object('accountId', $1)) WHERE id = $3;
-- A quoted "row" is a function of the application, not the row constructor.
UPDATE events SET (kind, payload) = "row"($1, jsonb_build_object('accountId', $2)) WHERE id = $3;
