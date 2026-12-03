CREATE TABLE public.items (id integer, label text);
ALTER CONVERSION previous_conversion RENAME TO new_conversion;
ALTER INDEX ALL IN TABLESPACE previous_space SET TABLESPACE new_space;
ALTER TABLE ALL IN TABLESPACE previous_space SET TABLESPACE new_space;
CREATE TABLE public.later (id integer);
