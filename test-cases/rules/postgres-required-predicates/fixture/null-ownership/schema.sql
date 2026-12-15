CREATE TABLE public.items (id int, deleted_at timestamp);
CREATE SCHEMA live;
CREATE SCHEMA archive;
CREATE TABLE live.items (id int, deleted_at timestamp);
CREATE TABLE archive.items (id int, deleted_at timestamp);
CREATE TABLE orders (id int);
CREATE TABLE entries (deleted_at timestamp, status text);
CREATE TABLE extras (extra_id int);
CREATE TABLE notes (note_id int);
