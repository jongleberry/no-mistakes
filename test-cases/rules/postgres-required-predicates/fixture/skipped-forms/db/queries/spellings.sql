UPDATE users SET locked = false WHERE id = $1;
DELETE FROM users WHERE "deletedat" IS NULL AND id = $1;
UPDATE notes SET locked = false WHERE id = $1;
DELETE FROM notes WHERE id = $1;
UPDATE jobs SET locked = false WHERE id = $1;
DELETE FROM jobs WHERE id = $1;
UPDATE drafts SET locked = false WHERE id = $1;
DELETE FROM drafts WHERE id = $1;
