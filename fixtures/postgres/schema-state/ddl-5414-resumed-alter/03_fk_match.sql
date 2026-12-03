CREATE TABLE match_targets (a int, b int, PRIMARY KEY (a, b));
CREATE TABLE match_root (
    id int, a int, b int,
    CONSTRAINT parent_full FOREIGN KEY (a, b) REFERENCES match_targets MATCH FULL
) PARTITION BY RANGE (id);
CREATE TABLE match_child (
    id int, a int, b int,
    CONSTRAINT own_simple FOREIGN KEY (a, b) REFERENCES match_targets MATCH SIMPLE
);
ALTER TABLE match_root ATTACH PARTITION match_child DEFAULT;

CREATE TABLE simple_root (
    id int, a int, b int,
    CONSTRAINT parent_implicit FOREIGN KEY (a, b) REFERENCES match_targets
) PARTITION BY RANGE (id);
CREATE TABLE simple_child (
    id int, a int, b int,
    CONSTRAINT comparable_local FOREIGN KEY (a, b) REFERENCES match_targets MATCH SIMPLE
);
ALTER TABLE simple_root ATTACH PARTITION simple_child DEFAULT;
