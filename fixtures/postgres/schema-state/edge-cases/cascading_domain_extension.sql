CREATE DOMAIN email_addr AS text;
DO $$
BEGIN
    CREATE DOMAIN nested_addr AS email_addr;
END;
$$;
CREATE DOMAIN disposable AS integer;
DROP DOMAIN disposable RESTRICT;

CREATE SCHEMA fallback;
CREATE DOMAIN fallback.contingent_addr AS integer;
SET search_path = public, fallback;
CREATE DOMAIN contingent_addr AS text;
DO $$
BEGIN
    IF current_setting('app.drop_address', true) = 'on' THEN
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
