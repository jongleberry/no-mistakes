SELECT COUNT(*) > 0 FROM post_reads;

WITH watched AS (
  SELECT DISTINCT post_id FROM post_reads
)
SELECT p.id FROM posts AS p WHERE p.id IN (SELECT post_id FROM watched);

SELECT COUNT(DISTINCT p.id) FROM posts AS p WHERE p.created_at IS NOT NULL;

SELECT p.id
FROM posts AS p
JOIN (SELECT DISTINCT post_id, created_at FROM post_reads) AS reads ON reads.post_id = p.id
ORDER BY COALESCE(reads.created_at, p.created_at);
