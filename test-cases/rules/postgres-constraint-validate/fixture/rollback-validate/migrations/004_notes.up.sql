-- The same as a pair of files: only the down file validates it.
ALTER TABLE notes ADD CONSTRAINT notes_body_check CHECK (length(body) > 2) NOT VALID;
