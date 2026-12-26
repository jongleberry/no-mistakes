SELECT * FROM ROWS FROM (unnest($1::int[]), unnest($2::text[])) AS u(id, label);
SELECT * FROM ROWS FROM (orchard.unnest($1::int[]), unnest($2::text[])) AS u(id, label);
