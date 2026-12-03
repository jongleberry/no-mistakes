CREATE SCHEMA sequence_compat;
CREATE TABLE sequence_compat."Owning Table" ("Row ID" integer);
CREATE SEQUENCE sequence_compat."Owned Sequence";
ALTER SEQUENCE sequence_compat."Owned Sequence" OWNER TO CURRENT_ROLE;
ALTER SEQUENCE sequence_compat."Owned Sequence" OWNER TO SESSION_USER;
ALTER SEQUENCE IF EXISTS sequence_compat.absent OWNER TO fixture_role;
ALTER SEQUENCE sequence_compat."Owned Sequence" OWNED BY sequence_compat."Owning Table"."Row ID";
CREATE SEQUENCE sequence_compat.detached;
ALTER SEQUENCE sequence_compat.detached OWNED BY sequence_compat."Owning Table"."Row ID";
ALTER SEQUENCE sequence_compat.detached OWNED BY NONE;
CREATE TABLE sequence_compat.identity_holder (id integer NOT NULL);
ALTER TABLE sequence_compat.identity_holder ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
  START WITH 7 SEQUENCE NAME sequence_compat.custom_identity INCREMENT BY 2
);
