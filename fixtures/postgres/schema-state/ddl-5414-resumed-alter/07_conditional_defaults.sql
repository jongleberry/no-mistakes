CREATE TABLE recursive_default (id int DEFAULT 1);
CREATE TABLE recursive_default_child () INHERITS (recursive_default);
CREATE TABLE only_default (id int DEFAULT 2);
CREATE TABLE only_default_child () INHERITS (only_default);
DO $body$
BEGIN
    IF current_setting('ddl_review.change_default', true) = 'on' THEN
        EXECUTE 'ALTER TABLE recursive_default ALTER COLUMN id SET DEFAULT 5';
        EXECUTE 'ALTER TABLE ONLY only_default ALTER COLUMN id SET DEFAULT 6';
    END IF;
END;
$body$;
