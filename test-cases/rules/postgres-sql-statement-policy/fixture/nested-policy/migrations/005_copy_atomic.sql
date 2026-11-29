COPY job_history (statement_text) FROM STDIN;
CREATE PROCEDURE pretend() LANGUAGE SQL BEGIN ATOMIC DROP TABLE protected; END;
\.

CREATE PROCEDURE real_migration() LANGUAGE SQL
BEGIN ATOMIC
    INSERT INTO jobs (id) VALUES (1);
END;
ALTER TABLE jobs ADD COLUMN started_at timestamp;
