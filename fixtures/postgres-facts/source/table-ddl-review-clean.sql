CREATE TABLE t (a int, FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET NULL (a));
ALTER TABLE t ADD FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET DEFAULT /* action */ (a);
ALTER TABLE t ALTER COLUMN a SET STATISTICS 100, ADD PRIMARY KEY (a, period_range WITHOUT OVERLAPS);
CREATE INDEX i ON t USING gist (a gist_trgm_ops(siglen=32));
CREATE INDEX j ON t USING gist (a gist_trgm_ops(SIGLEN=32));
CREATE INDEX k ON t USING gist (a gist_trgm_ops("SIGLEN"=32));
CREATE INDEX l ON t USING gist (a custom_ops(label='ABC'));
CREATE INDEX m ON t USING gist (a custom_ops(label='abc'));
CREATE TABLE meadow (a int, PRIMARY KEY (a), NOT NULL a);
