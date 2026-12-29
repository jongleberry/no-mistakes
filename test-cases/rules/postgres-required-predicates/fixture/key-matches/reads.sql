SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id;
SELECT r.id FROM records r JOIN unrelated v ON v.record_id = r.id;
SELECT r.id FROM records r WHERE r.id = $1;
SELECT r.id FROM records r;
