CREATE SCHEMA archive;
CREATE TABLE archive.events (
    started pg_catalog.timestamp(7),
    ended pg_catalog.timestamptz(8),
    clock_time pg_catalog.time(9),
    clocks pg_catalog.timetz(7)[],
    boundary pg_catalog.timestamp(6),
    precise pg_catalog.time(3)
);
CREATE VIEW public.event_times AS
SELECT started, ended, clock_time, clocks, boundary, precise FROM archive.events;
