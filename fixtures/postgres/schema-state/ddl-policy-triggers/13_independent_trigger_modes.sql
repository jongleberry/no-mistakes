CREATE SCHEMA app_ddl;
SET search_path TO app_ddl, pg_catalog;
CREATE TABLE recipients (id integer PRIMARY KEY);
CREATE TABLE dispatches (day integer, recipient_id integer) PARTITION BY RANGE (day);
CREATE TABLE dispatches_recent PARTITION OF dispatches DEFAULT;
ALTER TABLE dispatches_recent ADD CONSTRAINT dispatch_recipient
FOREIGN KEY (recipient_id) REFERENCES recipients (id);
CREATE FUNCTION audit_dispatch() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER insert_dispatch AFTER INSERT ON dispatches FOR ROW
EXECUTE FUNCTION audit_dispatch();
ALTER TABLE dispatches_recent DISABLE TRIGGER insert_dispatch;
CREATE TRIGGER update_dispatch AFTER UPDATE ON dispatches FOR EACH ROW
EXECUTE FUNCTION audit_dispatch();
CREATE TRIGGER delete_dispatch AFTER DELETE ON dispatches FOR STATEMENT
EXECUTE FUNCTION audit_dispatch();
CREATE TRIGGER truncate_dispatch AFTER TRUNCATE ON dispatches FOR EACH STATEMENT
EXECUTE FUNCTION audit_dispatch();
