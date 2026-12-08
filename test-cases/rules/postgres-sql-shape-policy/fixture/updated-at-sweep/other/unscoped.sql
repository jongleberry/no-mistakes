-- Outside include: ['sweeps/**'], so not checked by updated-at-sweep application
SELECT id FROM orders WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;
