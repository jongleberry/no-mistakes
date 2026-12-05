CREATE TABLE parents (
    id integer PRIMARY KEY
);
CREATE TABLE measurements (
    parent_id integer,
    value integer CONSTRAINT inline_positive CHECK (value > 0) NOT ENFORCED,
    CONSTRAINT table_positive CHECK (value > 0) NOT ENFORCED,
    CONSTRAINT active_positive CHECK (value > 0),
    CONSTRAINT fk_not_enforced FOREIGN KEY (parent_id) REFERENCES parents (id) NOT ENFORCED,
    CONSTRAINT fk_enforced FOREIGN KEY (parent_id) REFERENCES parents (id)
);
