SELECT a.code FROM entries a WHERE LOWER(a.code) = LOWER(a.label);
SELECT a.code FROM entries a JOIN labels b ON LOWER(a.label) = LOWER(b.code) WHERE a.parent_id = $1;
