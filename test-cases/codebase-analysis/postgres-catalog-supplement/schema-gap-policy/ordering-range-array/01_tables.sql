CREATE TYPE status AS ENUM ('ready', 'done');
CREATE TABLE events (LIKE missing_source INCLUDING ALL);
