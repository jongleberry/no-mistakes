ALTER TABLE children ADD CONSTRAINT child_ready CHECK (ready) NOT VALID;
ALTER TABLE children ADD CONSTRAINT child_pending CHECK (pending) NOT VALID;
