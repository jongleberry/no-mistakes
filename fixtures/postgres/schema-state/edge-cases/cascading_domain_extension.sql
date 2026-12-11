CREATE DOMAIN email_addr AS text;
DO $$
BEGIN
    CREATE DOMAIN nested_addr AS email_addr;
END;
$$;
CREATE DOMAIN disposable AS integer;
DROP DOMAIN disposable RESTRICT;

CREATE DOMAIN contingent_addr AS text;
DO $$
BEGIN
    IF current_setting('server_version_num')::integer < 1 THEN
        EXECUTE 'DROP DOMAIN contingent_addr';
    END IF;
END;
$$;
CREATE TABLE contingent_users (email contingent_addr);
CREATE TABLE users (
    id integer PRIMARY KEY,
    email email_addr
);
DROP DOMAIN email_addr CASCADE;

CREATE TABLE ext_items (
    id integer PRIMARY KEY
);
DROP EXTENSION IF EXISTS sample_ext CASCADE;
