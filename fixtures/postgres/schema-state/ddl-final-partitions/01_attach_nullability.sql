CREATE TABLE attach_root (id int, local_value int, inherited_value int NOT NULL)
PARTITION BY RANGE (id);
CREATE TABLE attach_child (
    id int,
    local_value int CONSTRAINT independent_not_null NOT NULL,
    inherited_value int CONSTRAINT shared_not_null NOT NULL
) PARTITION BY RANGE (id);
CREATE TABLE attach_leaf PARTITION OF attach_child DEFAULT;

ALTER TABLE attach_root ATTACH PARTITION attach_child DEFAULT;
ALTER TABLE attach_root ALTER COLUMN local_value SET NOT NULL;
ALTER TABLE attach_root ALTER COLUMN local_value DROP NOT NULL;
ALTER TABLE attach_root ALTER COLUMN inherited_value DROP NOT NULL;
