SET search_path TO "$user", public;
COMMENT ON VIEW summary IS 'inventory';
COMMENT ON MATERIALIZED VIEW totals IS 'aggregates';
