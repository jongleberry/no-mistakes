CREATE TABLE dyes (id integer PRIMARY KEY);
CREATE TABLE cloth (id integer, dye_id integer, trim_id integer) PARTITION BY RANGE (id);
CREATE TABLE strips PARTITION OF cloth (
    CONSTRAINT strips_trim_fk FOREIGN KEY (trim_id) REFERENCES dyes (id)
) FOR VALUES FROM (0) TO (5);
CREATE TABLE rolls PARTITION OF cloth (
    CONSTRAINT cloth_dye_fk FOREIGN KEY (trim_id) REFERENCES dyes (id)
) FOR VALUES FROM (5) TO (10);
