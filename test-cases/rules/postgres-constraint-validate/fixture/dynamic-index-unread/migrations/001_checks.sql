CREATE TABLE votes (id uuid PRIMARY KEY, weight int);
ALTER TABLE votes ADD CONSTRAINT votes_weight_check CHECK (weight > 0) NOT VALID;
ALTER TABLE votes VALIDATE CONSTRAINT votes_weight_check;
