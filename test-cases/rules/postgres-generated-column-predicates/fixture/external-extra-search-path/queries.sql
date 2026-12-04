SET search_path = public;
SELECT * FROM events WHERE created_at > $1;
SELECT * FROM archive.events WHERE created_at > $1;
SET search_path = archive, public;
SELECT * FROM events WHERE created_at > $1;
