COMMENT ON COLUMN another_database.public.comments_target.label IS 'different database';
COMMENT ON COLUMN label IS 'missing table name';
CREATE TRIGGER incomplete AFTER INSERT ON public.comments_target;
DROP TRIGGER IF EXISTS retained;
