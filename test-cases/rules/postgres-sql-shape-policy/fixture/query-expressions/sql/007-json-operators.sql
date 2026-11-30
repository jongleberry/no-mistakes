SELECT count(payload @> '{"a":1}'::jsonb) FROM events;
SELECT count(payload <@ '{"a":1}'::jsonb) FROM events;
SELECT count(payload ? 'a') FROM events;
SELECT count(payload ?& ARRAY['a', 'b']) FROM events;
SELECT count(payload ?| ARRAY['a', 'b']) FROM events;
SELECT count(payload -> 'a'), count(payload ->> 'a') FROM events;
