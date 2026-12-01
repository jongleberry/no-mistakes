CREATE TABLE "Events" (a int PRIMARY KEY, b int);
CREATE INDEX idx_a ON "Events" (a);
CREATE INDEX idx_a_b ON "Events" (a, b);
