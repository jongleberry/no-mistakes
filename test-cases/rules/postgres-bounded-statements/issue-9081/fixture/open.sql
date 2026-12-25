-- Each query, or a subquery in it, can return any number of rows.
-- The condition of the partial index is not proven, or is proven in the other arm only.
SELECT id FROM live_members WHERE LOWER(handle) = ANY($1);
SELECT id FROM live_members WHERE (id = $1 AND deleted_at IS NULL) OR LOWER(handle) = ANY($2);
-- One arm tests a column that is not unique.
SELECT id FROM members WHERE LOWER(handle) = ANY($1) OR city = $2;
SELECT id FROM members WHERE LOWER(handle) = ANY($1) OR LOWER(city) = ANY($2);
SELECT id FROM hosts WHERE LOWER(name) = ANY($1) OR id IS NOT NULL;
-- The list excludes rows.
SELECT id FROM members WHERE NOT (LOWER(handle) = ANY($1));
SELECT id FROM members WHERE LOWER(handle) NOT IN ($1, $2);
SELECT id FROM members WHERE LOWER(handle) <> ANY($1);
SELECT id FROM hosts WHERE NOT (LOWER(name) = ANY($1));
-- The cast or the function gives many rows the same value.
SELECT id FROM members WHERE LOWER(handle)::varchar(3) = ANY($1);
SELECT id FROM members WHERE LOWER(handle::varchar(3)) = ANY($1);
SELECT id FROM hosts WHERE LOWER(name::varchar(3)) = ANY($1);
SELECT id FROM hosts WHERE LOWER(name)::varchar(3) = $1;
SELECT id FROM hosts WHERE LEFT(name, 3) = ANY($1);
SELECT id FROM hosts WHERE UPPER(name) = ANY($1) OR BTRIM(name) = $2;
-- A null handle matches, and the index does not hold null handles.
SELECT id FROM members WHERE LOWER(handle) IS NOT DISTINCT FROM $1;
SELECT id FROM members WHERE id = $1 OR LOWER(handle) IS NOT DISTINCT FROM $2;
SELECT id FROM loose_names WHERE LOWER(name) IS NOT DISTINCT FROM $1;
SELECT id FROM members WHERE COALESCE(LOWER(handle), '') = ANY($1);
-- The list comes from rows without a limit.
SELECT id FROM members WHERE LOWER(handle) IN (SELECT LOWER(name) FROM hosts);
SELECT id FROM members WHERE LOWER(handle) = ANY(ARRAY(SELECT LOWER(name) FROM hosts));
SELECT id FROM members WHERE LOWER(handle) = ANY(ARRAY[city]);
-- Only one column of the key is fixed.
SELECT id FROM teams WHERE UPPER(name) = ANY($1);
SELECT id FROM racks WHERE LOWER(name) = ANY($1);
-- No CHECK makes the column equal to its lower-case form for each row.
SELECT id FROM raw_names WHERE LOWER(name) = ANY($1);
SELECT id FROM late_names WHERE LOWER(name) = ANY($1);
SELECT id FROM either_names WHERE LOWER(name) = ANY($1);
-- A positional alias gives the name to another column.
SELECT id FROM members AS m(id, city, handle) WHERE LOWER(handle) = ANY($1);
SELECT id FROM hosts AS h(id, note, name) WHERE LOWER(name) = ANY($1);
-- The outer lookup is by primary key, but the list reads each host.
SELECT id FROM members WHERE id = $1 AND LOWER(handle) IN (SELECT name FROM hosts);
SELECT id FROM members WHERE id = $1 AND LOWER(handle) = ANY(ARRAY(SELECT name FROM hosts));
-- Self-join: only one side is fixed, and the other matches any number of rows.
SELECT a.id, b.id FROM members AS a JOIN members AS b ON b.city = a.city WHERE LOWER(a.handle) = ANY($1);
SELECT a.id, b.id FROM hosts AS a JOIN hosts AS b ON b.note = a.note WHERE LOWER(a.name) = ANY($1);
-- The CHECK is on hosts, and the list tests the column of the table without it.
SELECT h.id FROM hosts AS h JOIN raw_names AS r ON r.id = h.id WHERE LOWER(r.name) = ANY($1);
-- The list after a cast or COALESCE reads each host.
SELECT id FROM members WHERE id = $1 AND id::text IN (SELECT name FROM hosts);
SELECT id FROM members WHERE id = $1 AND COALESCE(handle, city) IN (SELECT name FROM hosts);
-- The list compares with the outer row, but on no key of its table.
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE h.note = m.city);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE LOWER(h.note) = LOWER(m.city));
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT r.name FROM raw_names AS r WHERE LOWER(r.name) = m.city);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT l.city FROM live_members AS l WHERE LOWER(l.handle) = m.city);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT t.name FROM teams AS t WHERE UPPER(t.name) = m.city);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT h.name FROM hosts AS h WHERE LOWER(h.name) = m.city OR h.note = m.city);
SELECT id FROM members AS m WHERE m.id = $1 AND LOWER(m.handle) IN (SELECT q.name FROM (SELECT h.name, h.note FROM hosts AS h) AS q WHERE q.note = m.city);
-- A row comparison without a key, and a view without a CHECK on its key.
SELECT id FROM hosts WHERE (note, note) = ($1, $2);
SELECT note FROM host_view WHERE LOWER(name) = $1;
-- The rows of raw_names have no limit; the update finds hosts by its key.
WITH q AS (SELECT j.k FROM raw_names AS r CROSS JOIN LATERAL my_rows(r.note) AS j(k)) UPDATE hosts AS h SET note = 'x' FROM q WHERE LOWER(h.name) = q.k;
-- The derived table shows a column without a key as name, or a null that COALESCE replaces.
SELECT q.name FROM (SELECT note AS name FROM hosts) AS q WHERE LOWER(q.name) = $1;
SELECT q.name FROM (SELECT NULL::text AS name FROM hosts) AS q WHERE COALESCE(q.name, $1) = $2;
-- The list after an expression on a derived table reads each row.
SELECT q.id FROM (SELECT name, id FROM hosts) AS q WHERE q.id = $1 AND LOWER(q.name) IN (SELECT name FROM raw_names);
-- The derived table returns the fields of a composite value, not the columns of hosts.
SELECT q.id FROM (SELECT (h.payload).* FROM hosts AS h) AS q WHERE q.id = $1;
SELECT q.id FROM (SELECT (h.payload).*, h.note FROM hosts AS h) AS q WHERE q.id = $1;
-- The CTE gives other names to the columns of hosts: its id is the name, and its name the note.
WITH q (key, id, name) AS (SELECT * FROM hosts) SELECT q.key FROM q WHERE q.name = $1;
-- m.* returns the columns of the outer row once for each host.
SELECT q.id FROM members AS m CROSS JOIN LATERAL (SELECT m.* FROM hosts AS h) AS q WHERE m.id = $1 AND q.id = $2;
-- RETURNING names columns of the target, and not the source of each value.
WITH q AS (INSERT INTO late_names SELECT * FROM raw_names RETURNING *) SELECT q.id FROM q WHERE q.id = $1;
WITH q AS (INSERT INTO slugs (slug, note) SELECT h.name, h.note FROM hosts AS h UNION ALL SELECT l.name, NULL FROM late_names AS l RETURNING note, slug) SELECT q.slug FROM q WHERE q.note = $1;
WITH q AS (INSERT INTO members (handle, id, city) SELECT NULL, h.id, h.note FROM hosts AS h RETURNING city, id, handle) SELECT q.id FROM q WHERE q.city = $1;
-- The value is computed from two derived tables, and no key bounds either.
SELECT q.label FROM (SELECT a.name || b.name AS label FROM (SELECT name FROM hosts) AS a, (SELECT name FROM raw_names) AS b) AS q WHERE q.label = $1;
-- With a null $1, each row matches.
SELECT q.name FROM (SELECT NULL::text AS name FROM hosts) AS q WHERE q.name IS NOT DISTINCT FROM $1;
-- The expression has no single base column, or its table has an OR; the list still reads each row.
SELECT q.id FROM (SELECT name, note, id FROM hosts) AS q WHERE q.id = $1 AND COALESCE(q.name, q.note) IN (SELECT name FROM raw_names);
SELECT q.id FROM (SELECT note || '' AS label, id FROM hosts) AS q WHERE q.id = $1 AND LOWER(q.label) IN (SELECT name FROM raw_names);
SELECT q.id FROM (SELECT name, id FROM hosts WHERE id = $1 OR id = $2) AS q WHERE LOWER(q.name) IN (SELECT name FROM raw_names);
