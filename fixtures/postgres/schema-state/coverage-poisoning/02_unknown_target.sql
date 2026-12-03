CREATE TABLE before_opaque (
  id bigint PRIMARY KEY
);

-- Unknown-target opaque statement: marks every relation defined before this line Unknown.
ALTER TABLE ALL IN SCHEMA public SET TABLESPACE fast_ssd;

CREATE TABLE after_opaque (
  id bigint PRIMARY KEY
);
