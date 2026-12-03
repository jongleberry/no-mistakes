CREATE TABLE indexed_routes (region int, payload text)
PARTITION BY RANGE (region);
CREATE TABLE indexed_routes_leaf PARTITION OF indexed_routes DEFAULT;
CREATE INDEX routes_lookup ON indexed_routes (lower(payload), (region + 1), (region + 2));
