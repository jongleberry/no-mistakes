SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.deleted_at IS NULL) AS k;
SELECT * FROM ((items i CROSS JOIN history h) AS j JOIN tags t ON j.deleted_at IS NULL) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j LEFT JOIN tags t ON j.deleted_at IS NULL) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.deleted_at IS NULL AND t.id = j.log_id) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.deleted_at IS NULL OR t.id = j.log_id) AS k;
SELECT * FROM ((items i CROSS JOIN history h) AS j JOIN tags t ON j.deleted_at IS NULL AND t.id = 1) AS k;
