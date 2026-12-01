BEGIN ISOLATION LEVEL SERIALIZABLE;
DO $$ BEGIN NULL; END $$;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;
