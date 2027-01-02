CREATE TABLE copied (LIKE base, paused boolean);
CREATE TABLE parts (paused boolean) PARTITION BY LIST (paused);
CREATE TABLE leaf PARTITION OF parts DEFAULT;
CREATE TABLE projected AS SELECT true AS paused;
