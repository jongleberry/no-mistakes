ALTER TABLE sub_events
  ADD CONSTRAINT sub_events_account_fk
  FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE;
