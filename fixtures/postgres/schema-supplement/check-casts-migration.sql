CREATE TABLE entries (
  name text,
  code varchar(16),
  status varchar(16),
  label text,
  tags varchar(16)[],
  CONSTRAINT name_non_empty CHECK (name <> ''),
  CONSTRAINT code_non_empty CHECK (code <> ''),
  CONSTRAINT status_allowed CHECK (status IN ('open', 'closed')),
  CONSTRAINT local_non_empty CHECK (name <> '') NO INHERIT,
  CONSTRAINT no_inherit_drift CHECK (name <> '') NO INHERIT,
  CONSTRAINT type_changed_non_empty CHECK (label <> ''),
  CONSTRAINT grouping_drift CHECK ((name <> '' OR code <> '') AND status <> ''),
  CONSTRAINT array_cast_drift CHECK (tags::text <> ''),
  CONSTRAINT custom_fn_drift CHECK (validate_code(code)),
  CONSTRAINT custom_fn_parens CHECK (validate_code((code))),
  CONSTRAINT null_group_drift CHECK (validate_bool((name <> '' OR code <> '') IS NULL))
);
