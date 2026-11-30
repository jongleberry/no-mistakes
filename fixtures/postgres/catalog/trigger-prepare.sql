PREPARE write_later AS INSERT INTO audit_log (id) VALUES (1);
PREPARE lock_later AS SELECT id FROM jobs FOR UPDATE;
DEALLOCATE write_later;
DEALLOCATE lock_later;
UPDATE jobs SET status = 'ready';
