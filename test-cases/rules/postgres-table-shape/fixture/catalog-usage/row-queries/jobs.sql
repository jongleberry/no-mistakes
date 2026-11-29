UPDATE jobs SET audit_note = 'claimed' WHERE id = 1;
SELECT row_to_json(job.*) FROM jobs job;
