SELECT count(payload IS JSON) FROM events;
SELECT count(payload IS NOT JSON) FROM events;
SELECT count(name IS NORMALIZED) FROM events;
SELECT count(name IS NOT NORMALIZED) FROM events;
