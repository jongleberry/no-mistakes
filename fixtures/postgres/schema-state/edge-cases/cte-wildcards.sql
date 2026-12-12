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
