-- *: prevents: duplicate claims; writer: retry worker
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;

/*
 * *: prevents: duplicate claims; writer: retry worker
 */
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
