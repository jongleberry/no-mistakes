CREATE TABLE t (id integer PRIMARY KEY, n integer, a integer[]);
CREATE TABLE c (tenant integer, id integer, n integer, a integer[], CONSTRAINT c_key UNIQUE (tenant, id));
CREATE TABLE e (id integer, email text, a integer[]);
CREATE UNIQUE INDEX e_id_email ON e (id, lower(email));
CREATE TABLE g (n integer, slot integer GENERATED ALWAYS AS (n + 1) STORED UNIQUE, a integer[]);
CREATE TABLE q ("Id" integer PRIMARY KEY, id integer, a integer[]);
CREATE SEQUENCE s;
