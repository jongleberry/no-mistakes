CREATE SCHEMA loom;
CREATE TABLE loom.palette (
    id integer,
    shade loom.shade_code,
    PRIMARY KEY (id, shade)
);
CREATE TABLE loom.fabric (
    batch integer,
    dye_id integer,
    shade loom.shade_code,
    CONSTRAINT fabric_palette_fk FOREIGN KEY (dye_id, shade) REFERENCES loom.palette (id, shade)
) PARTITION BY RANGE (batch);
CREATE TABLE loom.bolts PARTITION OF loom.fabric FOR VALUES FROM (0) TO (10);
