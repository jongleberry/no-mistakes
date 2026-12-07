CREATE TABLE entries (
  label text,
  short_label varchar(2),
  CONSTRAINT changed_cast CHECK (label IN ('ab', 'cd')),
  CONSTRAINT changed_literals CHECK (label IN ('open', 'closed')),
  CONSTRAINT non_text_membership CHECK (short_label IN ('ab', 'cd'))
);
