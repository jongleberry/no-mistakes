SELECT a.code FROM entries a WHERE LOWER(a.code) = LOWER(a.label);
SELECT a.code FROM entries a JOIN labels b ON LOWER(a.label) = LOWER(b.code) WHERE a.parent_id = $1;
SELECT p.code FROM entries p WHERE EXISTS (SELECT 1 FROM entries c WHERE c.parent_id = p.id AND lower(c.code) = lower(p.code));
SELECT p.code FROM entries p WHERE EXISTS (SELECT 1 FROM labels c WHERE c.code = p.code AND lower(c.code) = lower(p.code));
SELECT p.code FROM entries p WHERE EXISTS (SELECT 1 FROM entries c WHERE c.parent_id = c.id AND lower(c.code) = lower(p.code));
SELECT p.code FROM entries p WHERE EXISTS (SELECT 1 FROM entries c WHERE c.parent_id > p.id AND lower(c.code) = lower(p.code));
SELECT q.code FROM entries q CROSS JOIN entries p WHERE EXISTS (SELECT 1 FROM entries c CROSS JOIN (SELECT 1 AS id) p WHERE c.parent_id = p.id AND lower(c.code) = lower(q.code));
