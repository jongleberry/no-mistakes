CREATE TABLE public.items (id int, deleted_at timestamp);
CREATE SCHEMA live;
CREATE SCHEMA archive;
CREATE TABLE live.items (id int, deleted_at timestamp);
CREATE TABLE archive.items (id int, deleted_at timestamp);
CREATE TABLE orders (id int);
