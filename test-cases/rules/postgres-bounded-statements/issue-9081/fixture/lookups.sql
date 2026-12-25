-- Each lookup returns at most one row for each value that the caller gives.
SELECT id FROM members WHERE LOWER(handle) = $1;
SELECT id FROM members WHERE LOWER(handle) = ANY($1);
SELECT id FROM members WHERE LOWER(handle) = ANY($1::text[]);
SELECT id FROM members WHERE LOWER(handle) = ANY(ARRAY[$1, $2]);
SELECT id FROM members WHERE LOWER(handle) IN ($1, $2);
SELECT id FROM members WHERE LOWER(handle) IN (SELECT LOWER(name) FROM hosts WHERE id = $1);
SELECT id FROM members WHERE id = ANY($1) OR LOWER(handle) = $2;
SELECT id FROM members WHERE id = ANY($1) OR LOWER(handle) = ANY($2);
SELECT m.id FROM members AS m JOIN hosts AS h ON h.id = m.id WHERE LOWER(m.handle) = ANY($1);
-- The other column's test only removes rows.
SELECT id FROM members WHERE LOWER(handle) = ANY($1) AND NOT (city = $2);
-- The query repeats the condition of the partial index.
SELECT id FROM live_members WHERE LOWER(handle) = ANY($1) AND deleted_at IS NULL;
-- Other expression keys.
SELECT id FROM teams WHERE org_id = $1 AND UPPER(name) = ANY($2);
SELECT id FROM mails WHERE LOWER(address::text) = ANY($1);
SELECT id FROM mails WHERE id = $1 OR LOWER(address::text) = $2;
-- CHECK (name = lower(name)) makes the plain unique column equal to its lower-case form.
SELECT id FROM hosts WHERE id = ANY($1) OR name = ANY($2);
SELECT id FROM hosts WHERE id = ANY($1) OR LOWER(name) = ANY($2);
SELECT id FROM hosts WHERE LOWER(name) = $1;
SELECT id FROM zones WHERE LOWER(name) IN ($1, $2);
SELECT id FROM racks WHERE host_id = $1 AND LOWER(name) = ANY($2);
SELECT id FROM loose_names WHERE LOWER(name) = $1;
SELECT id FROM hosts WHERE LOWER(name) IS NOT DISTINCT FROM $1;
-- Joins: the key of one table fixes the primary key of the other.
SELECT a.id, b.city FROM members AS a JOIN members AS b ON b.id = a.id WHERE LOWER(a.handle) = ANY($1);
SELECT h.id FROM hosts AS h JOIN raw_names AS r ON r.id = h.id WHERE LOWER(h.name) = ANY($1);
-- A join that needs LOWER(name) to fix one value of the composite key.
SELECT k.id FROM racks AS k JOIN hosts AS h ON h.name = k.name AND k.host_id = h.id WHERE LOWER(k.name) = $1;
-- A view that shows the primary key of its table, with the CHECK of that table.
SELECT note FROM slug_view WHERE LOWER(short_name) = $1;
-- A row comparison is one comparison for each column.
SELECT id FROM hosts WHERE (id, note) = ($1, $2);
SELECT id FROM hosts WHERE (id, note) IN (($1, $2), ($3, $4));
-- The list reads one row for each outer row: by primary key,
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE h.id = m.id);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE h.id = COALESCE(m.id, $2));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE (h.id, h.note) = (m.id, m.city));
-- by a unique column that a CHECK folds,
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE LOWER(h.name) = m.city);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE LOWER(h.name) = LOWER(m.city));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE h.name = LOWER(m.city));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE LOWER(h.name) IN (m.city, m.handle));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE LOWER(h.name) = ANY(ARRAY[m.city, m.handle]));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT v.short_name FROM slug_view AS v WHERE LOWER(v.short_name) = m.city);
-- by a unique index on the expression,
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT o.city FROM members AS o WHERE LOWER(o.handle) = LOWER(m.city));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT t.name FROM teams AS t WHERE t.org_id = m.id AND UPPER(t.name) = m.city);
-- and through another query level.
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE h.id IN (SELECT r.id FROM raw_names AS r WHERE r.id = m.id));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE h.id = (SELECT r.id FROM raw_names AS r WHERE r.id = m.id));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT q.name FROM (SELECT h.name, h.id FROM hosts AS h) AS q WHERE q.id = m.id);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT q.name FROM (SELECT * FROM hosts) AS q WHERE q.id = m.id);
-- The expression tests a column that a derived table shows.
SELECT q.id FROM (SELECT name AS label, id FROM hosts) AS q WHERE LOWER(q.label) = ANY($1);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT q.name FROM (SELECT * FROM hosts) AS q WHERE LOWER(q.name) = m.city);
-- A row comparison with an expression key.
SELECT id FROM teams WHERE (org_id, UPPER(name)) IN (($1, $2), ($3, $4));
-- The derived table returns the columns of hosts under their own names.
SELECT q.id FROM (SELECT h.* FROM hosts AS h) AS q WHERE q.id = $1;
SELECT q.id FROM (SELECT hosts.* FROM hosts) AS q WHERE q.id = $1;
WITH q AS (TABLE hosts) SELECT q.id FROM q WHERE q.id = $1;
-- The expression has no single base column, but a key bounds the list.
SELECT q.id FROM (SELECT name, note, id FROM hosts) AS q WHERE q.id = $1 AND COALESCE(q.name, q.note) IN (SELECT r.name FROM raw_names AS r WHERE r.id = q.id);
SELECT q.id FROM (SELECT note || '' AS label, id FROM hosts) AS q WHERE q.id = $1 AND LOWER(q.label) IN (SELECT name FROM raw_names WHERE id = $2);
