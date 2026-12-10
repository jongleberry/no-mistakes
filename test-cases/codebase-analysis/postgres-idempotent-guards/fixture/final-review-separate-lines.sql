CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.entries (id integer);
CREATE TABLE books (LIKE historical.book_layout);
DO $$ BEGIN IF current_setting('migration.add_entry_column', true) = 'on' THEN ALTER TABLE public.entries ADD COLUMN label text; END IF; END $$;
