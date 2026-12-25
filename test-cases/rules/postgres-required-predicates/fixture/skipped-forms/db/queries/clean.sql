SELECT id FROM posts WHERE id = $1 AND deleted_at IS NULL;
UPDATE posts SET title = $2 WHERE id = $1 AND deleted_at IS NULL;
DELETE FROM posts WHERE id = $1 AND deleted_at IS NULL;
SELECT id FROM public.posts WHERE id = $1 AND deleted_at IS NULL;
UPDATE posts AS p SET title = a.name FROM authors a WHERE p.author_id = a.id AND p.deleted_at IS NULL;
DELETE FROM comments WHERE id = $1;
