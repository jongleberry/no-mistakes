CREATE TABLE uncertain_routes (region int PRIMARY KEY, payload int)
PARTITION BY RANGE (region);
CREATE TABLE uncertain_archive (region int PRIMARY KEY, payload int);
ALTER TABLE uncertain_archive ADD CONSTRAINT payload_guard
    EXCLUDE USING btree (payload WITH =);
ALTER TABLE uncertain_routes ATTACH PARTITION uncertain_archive DEFAULT;
