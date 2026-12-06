\restrict ReviewFixtureKey \\ BEGIN;
CREATE TABLE rolled_back (id integer);
ROLLBACK;
SET statement_timeout = 0;
CREATE TABLE retained (id integer);
\unrestrict ReviewFixtureKey
