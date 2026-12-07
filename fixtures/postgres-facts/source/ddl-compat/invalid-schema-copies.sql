ALTER INDEX .events_parent ATTACH PARTITION events_child;
ALTER INDEX events_parent ATTACH events_child;
ALTER INDEX events_parent ATTACH PARTITION;
ALTER INDEX events_parent ATTACH PARTITION events_child CASCADE;
CREATE TABLE incomplete_copy (LIKE events INCLUDING DEFAULTS;
CREATE TABLE unknown_copy_option (LIKE events INCLUDING REPLICA_IDENTITY);
