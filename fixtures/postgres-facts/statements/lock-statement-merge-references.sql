WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR UPDATE),
     removed AS (MERGE INTO prior USING jobs ON prior.id = jobs.id WHEN MATCHED THEN DELETE)
UPDATE scores s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.balance;

WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR UPDATE),
     removed AS (MERGE INTO jobs USING prior ON jobs.id = prior.id WHEN MATCHED THEN DELETE)
UPDATE scores s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.balance;
