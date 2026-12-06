CREATE TABLE public.source (id integer);
CREATE TABLE public.unrelated (id integer);
SELECT set_config('search_path', 'public' || '', false);
ALTER TABLE public.source ADD CONSTRAINT external_reference FOREIGN KEY (id) REFERENCES external_parent (id);
