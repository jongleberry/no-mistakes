CREATE TABLE entries (
  name text,
  code varchar(16),
  status varchar(16),
  label text,
  CONSTRAINT name_non_empty CHECK (name <> ''),
  CONSTRAINT code_non_empty CHECK (code <> ''),
  CONSTRAINT status_allowed CHECK (status IN ('open', 'closed')),
  CONSTRAINT local_non_empty CHECK (name <> '') NO INHERIT,
  CONSTRAINT no_inherit_drift CHECK (name <> '') NO INHERIT,
  CONSTRAINT type_changed_non_empty CHECK (label <> '')
);
