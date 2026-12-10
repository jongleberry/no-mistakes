CREATE SCHEMA app;
CREATE SCHEMA archive;
DROP ROUTINE IF EXISTS archive.retired(IN integer), archive.other(INOUT label text) RESTRICT;
