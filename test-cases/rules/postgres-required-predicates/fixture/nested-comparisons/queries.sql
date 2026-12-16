SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.id = $1) AS k(item_id, id);
SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN LATERAL (SELECT j.tenant_id AS copied) t ON j.tenant_id = t.copied) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.tenant_id = $1) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON t.tag_id = j.id AND $1 = j.tenant_id) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j LEFT JOIN tags t ON j.tenant_id = $1) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.tenant_id = $1 OR t.tag_id = 1) AS k;
