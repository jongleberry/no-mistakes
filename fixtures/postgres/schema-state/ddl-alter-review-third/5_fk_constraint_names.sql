CREATE TABLE fk_target (id int PRIMARY KEY);
CREATE TABLE fk_root (
    id int,
    CONSTRAINT fk FOREIGN KEY (id) REFERENCES fk_target,
    CONSTRAINT abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijk
        FOREIGN KEY (id) REFERENCES fk_target
) PARTITION BY RANGE (id);
CREATE TABLE fk_child (
    id int,
    CONSTRAINT fk CHECK (id > 0),
    CONSTRAINT fk_1 CHECK (id < 100),
    CONSTRAINT abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijk
        CHECK (id <> 10)
);
ALTER TABLE fk_root ATTACH PARTITION fk_child DEFAULT;
