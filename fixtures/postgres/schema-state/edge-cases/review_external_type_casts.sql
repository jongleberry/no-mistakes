CREATE SCHEMA external_types;
-- The managed baseline contributes external_types.mood.
CREATE TABLE external_types.ledger (label text, labels text[]);
ALTER TABLE external_types.ledger ADD CONSTRAINT ledger_array
CHECK ((labels::external_types.mood[]) IS NOT NULL);
ALTER TABLE external_types.ledger ADD CONSTRAINT ledger_scalar
CHECK ((label::external_types.mood) IS NOT NULL);
CREATE TABLE external_types.retained (id integer CHECK (id > 0));
DROP TYPE IF EXISTS external_types.mood CASCADE;
