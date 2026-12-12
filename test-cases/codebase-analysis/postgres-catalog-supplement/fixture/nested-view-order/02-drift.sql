CREATE OR REPLACE VIEW public.ranked AS
    SELECT score FROM (
        WITH batch AS (
            SELECT parcels.weight, parcels.weight + 1 AS score
            FROM public.parcels ORDER BY 1
        )
        SELECT batch.score FROM batch
    ) d;
