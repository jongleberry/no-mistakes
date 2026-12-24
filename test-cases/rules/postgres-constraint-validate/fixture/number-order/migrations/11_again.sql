-- No validate follows this second add.
ALTER TABLE accounts DROP CONSTRAINT accounts_email_check;
ALTER TABLE accounts ADD CONSTRAINT accounts_email_check CHECK (email LIKE '%@%') NOT VALID;
