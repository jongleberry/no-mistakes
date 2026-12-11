CREATE TABLE east (id integer) PARTITION BY RANGE (id);
CREATE TABLE east_default PARTITION OF east DEFAULT;
CREATE TABLE west (id integer) PARTITION BY RANGE (id);
CREATE TABLE west_default PARTITION OF west DEFAULT;
CREATE TABLE isolated (id integer) PARTITION BY RANGE (id);
CREATE TABLE isolated_default PARTITION OF isolated DEFAULT;
CREATE TABLE archive (id integer);

DO $migration$
BEGIN
  IF current_setting('app.east', true) = 'on' THEN
    ALTER TABLE east ATTACH PARTITION archive FOR VALUES FROM (0) TO (100);
  ELSE
    ALTER TABLE west ATTACH PARTITION archive FOR VALUES FROM (0) TO (100);
  END IF;
END
$migration$;
