CREATE TABLE public.parcels (weight integer NOT NULL);
CREATE VIEW public.ranked AS
    SELECT score FROM (
        WITH batch AS (
            SELECT parcels.weight, parcels.weight + 1 AS score
            FROM public.parcels ORDER BY score
        )
        SELECT batch.score FROM batch
    ) d;
CREATE VIEW public.first_score AS
    SELECT (
        WITH batch AS (
            SELECT parcels.weight + 1 AS score FROM public.parcels ORDER BY score
        )
        SELECT batch.score FROM batch LIMIT 1
    ) AS score;
COMMENT ON VIEW public.ranked IS 'Parcels in score order';
COMMENT ON VIEW public.first_score IS 'Lowest parcel score';
