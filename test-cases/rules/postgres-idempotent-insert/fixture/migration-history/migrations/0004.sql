CREATE TABLE stages (
  id int PRIMARY KEY,
  score int NOT NULL,
  rank_key int GENERATED ALWAYS AS (score + 1) STORED UNIQUE
);
INSERT INTO stages (id, score) VALUES (1, 10)
ON CONFLICT (rank_key) DO UPDATE SET score = EXCLUDED.score;
ALTER TABLE stages DROP COLUMN rank_key;
