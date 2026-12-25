UPDATE posts SET views = s.views FROM stats s WHERE posts.id = s.post_id AND deleted_at IS NULL;
DELETE FROM posts USING authors a WHERE posts.author_id = a.id AND deleted_at IS NULL;
UPDATE posts SET locked_at = now() WHERE id = (SELECT id FROM posts WHERE deleted_at IS NULL ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED);
UPDATE posts SET locked_at = now() WHERE id IN (SELECT id FROM posts WHERE deleted_at IS NULL LIMIT 10 FOR UPDATE SKIP LOCKED);
UPDATE posts SET locked_at = now() FROM (SELECT id FROM posts WHERE deleted_at IS NULL LIMIT 1) next WHERE posts.id = next.id;
WITH next AS (SELECT id FROM posts WHERE deleted_at IS NULL LIMIT 1) UPDATE posts SET locked_at = now() FROM next WHERE posts.id = next.id;
WITH next AS (SELECT id AS post_id FROM posts WHERE deleted_at IS NULL) UPDATE posts SET locked_at = now() FROM next WHERE posts.id = next.post_id;
UPDATE posts SET deleted_at = NULL WHERE id = $1;
UPDATE posts SET deleted_at = NULL WHERE id = $1 AND deleted_at IS NOT NULL;
DELETE FROM posts WHERE deleted_at < now() - interval '30 days';
DELETE FROM posts WHERE now() - deleted_at > interval '30 days';
DELETE FROM posts WHERE deleted_at + interval '30 days' < now();
-- Named, so not judged, although the predicate would be right here.
UPDATE posts SET deleted_at = now() WHERE id = $1;
