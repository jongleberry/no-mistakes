-- culls is rebuilt across files: the constraint is created here.
CREATE TABLE culls (a integer, b integer, UNIQUE (a, b));
