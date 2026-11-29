export const importedReasonLock = `-- deadlock-safe: rationale in another file
SELECT id FROM accounts WHERE id = 8 FOR UPDATE`;
