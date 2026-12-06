CREATE SCHEMA forgotten;
-- The managed baseline contributes forgotten.external_id(integer).
CREATE TABLE forgotten.invoices (id integer DEFAULT forgotten.external_id(1));
CREATE TABLE forgotten.generated_ids (
    id integer GENERATED ALWAYS AS (forgotten.external_id(1)) STORED PRIMARY KEY
);
CREATE TABLE forgotten.retained (id integer DEFAULT 5);
DROP FUNCTION IF EXISTS forgotten.external_id(integer) CASCADE;
DROP FUNCTION IF EXISTS forgotten.never_seen() CASCADE;
