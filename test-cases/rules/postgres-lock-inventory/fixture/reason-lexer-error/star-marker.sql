-- * lock reason: preserves the transaction sequence
SELECT id FROM jobs FOR UPDATE;
/*
 * * lock reason: guards a single mutation
 */
SELECT id FROM jobs FOR SHARE;
/*
 * lock reason: a decorated marker
 */
