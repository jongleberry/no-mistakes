WITH entries AS (SELECT 1 AS id, '' AS status),
     change AS (
         UPDATE entries t SET status = 'x'
         WHERE (t.id, t.status) IN (SELECT t.*)
     )
SELECT 1;
