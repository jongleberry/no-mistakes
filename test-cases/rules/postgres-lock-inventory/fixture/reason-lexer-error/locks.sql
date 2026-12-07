-- deadlock-safe: account cleanup conflicts with credit updates
SELECT id FROM accounts WHERE id = 1 FOR SHARE;
SELECT 'unterminated
