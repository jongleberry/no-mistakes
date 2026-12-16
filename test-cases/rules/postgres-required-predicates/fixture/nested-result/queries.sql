SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.deleted_at IS NULL) AS k;
SELECT * FROM ((items i CROSS JOIN history h) AS j JOIN tags t ON j.deleted_at IS NULL) AS k;
SELECT * FROM ((items i CROSS JOIN logs l) AS j LEFT JOIN tags t ON j.deleted_at IS NULL) AS k;
