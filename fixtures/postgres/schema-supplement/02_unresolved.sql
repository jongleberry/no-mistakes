ALTER INDEX ALL IN TABLESPACE old_space SET TABLESPACE new_space;
SELECT set_config('search_path', 'public' || '', false);
CREATE TABLE public.extra (id integer) INHERITS (accounts);
ALTER TABLE public.accounts ADD COLUMN archive_id integer REFERENCES account_archive (id);
ALTER TABLE public.accounts ADD CONSTRAINT archive_fk FOREIGN KEY (id) REFERENCES account_archive (id);
CREATE TABLE public.qualified (id integer);
