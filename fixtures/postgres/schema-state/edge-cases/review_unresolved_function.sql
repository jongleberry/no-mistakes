CREATE TABLE external_function_target (id integer CHECK (review_external.allowed(id)));
CREATE INDEX external_function_partial ON external_function_target (id) WHERE review_external.allowed(id);
DROP FUNCTION review_external.allowed(integer) CASCADE;
