UPDATE drafts SET id = s.post_id FROM stats s WHERE drafts.id = s.post_id AND deleted_at IS NULL;
UPDATE posts SET id = s.post_id FROM stats s WHERE posts.id = s.post_id AND deleted_at IS NULL;
