CREATE TABLE source_first (
    id int,
    CONSTRAINT shared CHECK (id > 0),
    CONSTRAINT local_only CHECK (id <> 1) NO INHERIT
);
CREATE TABLE source_second (
    id int,
    CONSTRAINT shared CHECK (id > 0)
);
CREATE TABLE inherited_target (
    CONSTRAINT local_only CHECK (id <> 2)
) INHERITS (source_first, source_second);
ALTER TABLE inherited_target NO INHERIT source_first;
