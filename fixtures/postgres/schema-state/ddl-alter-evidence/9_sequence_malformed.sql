ALTER SEQUENCE sequence_compat."Owned Sequence" OWNER TO;
ALTER SEQUENCE sequence_compat."Owned Sequence" OWNER TO CURRENT_ROLE trailing;
ALTER SEQUENCE sequence_compat."Owned Sequence" OWNED BY;
ALTER SEQUENCE sequence_compat."Owned Sequence" OWNED BY NONE trailing;
ALTER TABLE sequence_compat.identity_holder ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (SEQUENCE NAME);
CREATE TABLE sequence_compat.after_bad_sequence (id integer);
