SELECT id FROM posts WHERE id = $1;
UPDATE posts SET title = $2 WHERE id = $1;
DELETE FROM posts WHERE id = $1;
SELECT id FROM public.posts WHERE id = $1;
