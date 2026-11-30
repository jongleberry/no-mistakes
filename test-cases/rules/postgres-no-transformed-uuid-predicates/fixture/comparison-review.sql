SELECT (SELECT count(*) FROM children c WHERE lower(c.name) = lower(p.name)) FROM parents p;
SELECT a.id FROM parents a LEFT JOIN children b ON lower(a.name) = lower(b.name);
SELECT a.id FROM parents a, children b WHERE NOT (abs(a.n) > abs(b.n));
UPDATE accounts SET name = s.name FROM parents p, LATERAL (SELECT c.name FROM children c WHERE lower(c.name) = lower(p.name)) s WHERE accounts.id = 1;
