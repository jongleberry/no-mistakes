CREATE TYPE weekday AS ENUM ('mon', 'tue');

CREATE TABLE shipments (
  weekdays weekday[]
);
