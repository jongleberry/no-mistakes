CREATE TABLE public.packets (seq integer, sent boolean);
CREATE MATERIALIZED VIEW public.delivery AS
    WITH batch(number, delivered) AS (SELECT p.* FROM public.packets p),
         flags AS (SELECT batch.* FROM batch)
    SELECT count(*) FILTER (WHERE delivered) AS total FROM flags;
CREATE VIEW public.renamed AS
    WITH batch AS (SELECT * FROM public.packets)
    SELECT item.* FROM batch AS item(number, delivered);
CREATE VIEW public.ambiguous AS
    WITH batch AS (SELECT seq, seq FROM public.packets)
    SELECT batch.* FROM batch;
ALTER TABLE public.packets ADD COLUMN late integer;
CREATE VIEW public.labeled AS
    WITH batch AS (SELECT seq AS number FROM public.packets)
    SELECT batch.* FROM batch;
CREATE VIEW public.recursive_batch AS
    WITH RECURSIVE batch AS (SELECT seq FROM public.packets)
    SELECT batch.* FROM batch;
CREATE VIEW public.combined_batch AS
    WITH batch AS (SELECT seq FROM public.packets UNION SELECT seq FROM public.packets)
    SELECT batch.* FROM batch;
CREATE VIEW public.excess_names AS
    WITH batch(a, b) AS (SELECT seq FROM public.packets)
    SELECT batch.* FROM batch;
CREATE VIEW public.excess_aliases AS
    WITH batch AS (SELECT seq FROM public.packets)
    SELECT item.* FROM batch AS item(a, b);
CREATE VIEW public.joined_batch AS
    WITH first_batch AS (SELECT * FROM public.packets),
         second_batch AS (SELECT p.* FROM first_batch p JOIN public.packets q USING (seq))
    SELECT seq FROM second_batch;
