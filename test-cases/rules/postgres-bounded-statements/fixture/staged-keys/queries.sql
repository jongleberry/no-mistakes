UPDATE registry AS r SET active = false FROM pg_temp.candidates AS c WHERE r.id = c.id;
UPDATE registry SET active = false;
UPDATE unkeyed AS r SET active = false FROM pg_temp.candidates AS c WHERE r.id = c.id;
UPDATE scoped AS r SET active = false FROM pg_temp.candidates AS c WHERE r.id = c.id;
UPDATE scoped AS r SET active = false FROM pg_temp.candidates AS c WHERE r.id = c.id AND c.zone = r.zone;
UPDATE registry AS r SET active = false FROM pg_temp.candidates AS c WHERE r.id = c.id OR r.active;
UPDATE registry AS r SET active = false FROM candidates AS c WHERE r.id = c.id;
