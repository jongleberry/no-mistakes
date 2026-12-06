CREATE DOMAIN email_addr AS text;
CREATE TABLE users (
    id integer PRIMARY KEY,
    email email_addr
);
DROP DOMAIN email_addr CASCADE;

CREATE TABLE ext_items (
    id integer PRIMARY KEY
);
DROP EXTENSION IF EXISTS sample_ext CASCADE;
