SELECT foo$tag$ FROM jobs FOR UPDATE;
-- lock-reason: prevents: duplicates; writer: worker
SELECT id FROM accounts FOR UPDATE;
