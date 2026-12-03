CREATE TABLE reporting_copy AS TABLE public.source_rows;
CREATE TABLE matching_range PARTITION OF public.range_root FOR VALUES FROM (0) TO (100);
COMMENT TRIGGER notify ON public.source_rows IS 'missing ON';
COMMENT ON TRIGGER notify ON public.source_rows IS NULL unexpected;
