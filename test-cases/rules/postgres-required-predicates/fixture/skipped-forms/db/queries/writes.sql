UPDATE posts SET views = s.views FROM stats s WHERE posts.id = s.post_id;
DELETE FROM posts USING authors a WHERE posts.author_id = a.id;
UPDATE posts SET locked_at = now() WHERE id = (SELECT id FROM posts WHERE locked_at IS NULL LIMIT 1);
UPDATE posts SET locked_at = now() WHERE id IN (SELECT id FROM posts WHERE locked_at IS NULL LIMIT 10);
UPDATE posts SET locked_at = now() FROM (SELECT id FROM posts LIMIT 1) next WHERE posts.id = next.id;
WITH next AS (SELECT id FROM posts LIMIT 1) UPDATE posts SET locked_at = now() FROM next WHERE posts.id = next.id;
DELETE FROM posts WHERE created_at < now() - interval '30 days';
-- A comment or a string that spells deleted_at does not name the column.
UPDATE posts SET title = 'deleted_at' WHERE id = $1;
