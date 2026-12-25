-- A quoted column: restore, purge, claim.
UPDATE users SET "deletedAt" = NULL WHERE id = $1;
DELETE FROM users WHERE "deletedAt" < now() - interval '30 days';
WITH next AS (SELECT id FROM users WHERE "deletedAt" IS NULL LIMIT 1 FOR UPDATE SKIP LOCKED) UPDATE users SET locked = true FROM next WHERE users.id = next.id;
-- A boolean required `= false`.
UPDATE notes SET is_deleted = false WHERE id = $1;
DELETE FROM notes WHERE is_deleted = true AND updated_at < now() - interval '30 days';
WITH next AS (SELECT id FROM notes WHERE is_deleted = false LIMIT 1 FOR UPDATE SKIP LOCKED) UPDATE notes SET locked = true FROM next WHERE notes.id = next.id;
-- `IS FALSE` and `NOT`.
UPDATE jobs SET is_archived = false WHERE id = $1;
DELETE FROM jobs WHERE is_archived AND updated_at < now() - interval '30 days';
UPDATE drafts SET is_hidden = false WHERE id = $1;
DELETE FROM drafts WHERE is_hidden = true AND updated_at < now() - interval '30 days';
