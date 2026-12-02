-- REVIEWED-LOCK: prevents: overlapping requests; writer: worker retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;

-- lock-reason: prevents: overlapping requests; writer: worker retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE; SELECT id FROM jobs WHERE id = $2 FOR UPDATE;

-- no-mistakes-disable-next-line postgres-lock-reason
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
