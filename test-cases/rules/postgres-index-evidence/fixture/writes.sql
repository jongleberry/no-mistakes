DELETE FROM entries WHERE parent_id = $1 AND NOT (code = ANY($2));
UPDATE entries AS e SET label = $2 WHERE e.parent_id = $1 AND e.label = 'old';
DELETE FROM entries WHERE code = $1;
UPDATE entries SET label = $2 WHERE parent_id > $1;
DELETE FROM entries WHERE parent_id = ANY($1);
DELETE FROM entries WHERE parent_id = $1 OR code = $2;
UPDATE entries SET label = labels.label FROM labels WHERE entries.code = labels.code AND entries.parent_id = $1;
UPDATE entries SET label = labels.label FROM labels WHERE entries.id = $1 AND entries.parent_id = $2 AND entries.code = labels.code;
