INSERT INTO jobs AS j (audit_note) VALUES ('created') RETURNING row_to_json(j);
