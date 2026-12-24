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
