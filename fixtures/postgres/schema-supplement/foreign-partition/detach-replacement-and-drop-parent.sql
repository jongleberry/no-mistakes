ALTER TABLE events DETACH PARTITION events_archive;
DROP TABLE events;
