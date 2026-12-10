CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_first PARTITION OF events FOR VALUES FROM (0) TO (100);
CREATE TABLE events_second PARTITION OF events FOR VALUES FROM (100) TO (200);
CREATE TABLE events_third PARTITION OF events FOR VALUES FROM (200) TO (300);
CREATE TABLE events_fourth PARTITION OF events FOR VALUES FROM (300) TO (400);

CREATE TABLE audit (id integer) PARTITION BY RANGE (id);
CREATE TABLE audit_branch PARTITION OF audit DEFAULT PARTITION BY RANGE (id);
CREATE TABLE audit_leaf PARTITION OF audit_branch DEFAULT;

CREATE TABLE archive (id integer) PARTITION BY RANGE (id);
CREATE TABLE archive_branch PARTITION OF archive DEFAULT PARTITION BY RANGE (id);
CREATE TABLE archive_leaf PARTITION OF archive_branch DEFAULT;

CREATE INDEX events_idx ON ONLY events (id);
CREATE INDEX audit_idx ON ONLY audit (id);
CREATE INDEX audit_branch_idx ON ONLY audit_branch (id);
CREATE INDEX archive_idx ON ONLY archive (id);
CREATE INDEX archive_other_idx ON ONLY archive (id);
CREATE INDEX archive_branch_idx ON ONLY archive_branch (id);
CREATE INDEX events_first_idx ON events_first (id);
ALTER INDEX events_idx ATTACH PARTITION events_first_idx;
ALTER INDEX audit_idx ATTACH PARTITION audit_branch_idx;
ALTER INDEX archive_other_idx ATTACH PARTITION archive_branch_idx;
COMMENT ON TABLE events IS 'Event partitions';
COMMENT ON COLUMN events_second.id IS 'Event identifier';
CREATE INDEX events_second_idx ON events_second (id);
ALTER INDEX events_idx ATTACH PARTITION events_second_idx;
CREATE INDEX events_third_idx ON events_third (id);
ALTER INDEX events_idx ATTACH PARTITION events_third_idx;
CREATE INDEX events_fourth_idx ON events_fourth (id);
ALTER INDEX events_idx ATTACH PARTITION events_fourth_idx;
ALTER INDEX events_idx ATTACH PARTITION events_fourth_idx;
CREATE INDEX audit_leaf_idx ON audit_leaf (id);
ALTER INDEX audit_branch_idx ATTACH PARTITION audit_leaf_idx;
