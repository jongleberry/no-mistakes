WITH recent AS (
  SELECT o.id, o.total, count(*) OVER (PARTITION BY o.user_id ORDER BY o.created_at) AS n
  FROM public.orders AS o
  WHERE o.created_at > now() - interval '7 days'
)
SELECT u.id, coalesce(u.name, 'anon') AS name, sum(r.total) AS spent
FROM public.users u
JOIN recent r ON r.id = u.id AND r.n > 1
LEFT JOIN LATERAL (SELECT max(p.id) AS pid FROM payments p WHERE p.user_id = u.id) lp ON true
WHERE u.id IN (SELECT user_id FROM accounts WHERE active) AND u.score BETWEEN 1 AND 10
GROUP BY u.id, u.name
HAVING sum(r.total) > 100
ORDER BY spent DESC, u.id
LIMIT 10;
INSERT INTO audit (user_id, note) SELECT id, 'seen' FROM users ON CONFLICT (user_id) DO UPDATE SET note = excluded.note RETURNING user_id;
UPDATE users SET score = score + 1 WHERE id = ANY(ARRAY[1, 2, 3]) AND EXISTS (SELECT 1 FROM orders WHERE orders.user_id = users.id);
DELETE FROM sessions USING users WHERE sessions.user_id = users.id AND users.deleted;
CREATE VIEW v AS SELECT id, CASE WHEN score > 5 THEN 'hi' ELSE 'lo' END AS tier FROM users;
SELECT * FROM generate_series(1, 3) AS g(i) ORDER BY i;
