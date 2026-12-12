CREATE TABLE public.parcels (id integer, weight integer);
CREATE VIEW public.ranked AS
    WITH batch AS (SELECT id + 1 AS score FROM public.parcels ORDER BY score)
    SELECT score FROM batch;
CREATE VIEW public.routed AS
    SELECT id AS parcel, weight AS id FROM public.parcels ORDER BY 1;
CREATE VIEW public.redirected AS
    SELECT id AS parcel, weight AS id FROM public.parcels ORDER BY id;
CREATE VIEW public.repeated AS
    WITH batch AS (
        SELECT weight AS id, weight AS id, id AS parcel FROM public.parcels ORDER BY id
    )
    SELECT parcel FROM batch;
