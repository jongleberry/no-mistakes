CREATE INDEX schema_quoted_a ON "App".things (a);
CREATE INDEX schema_plain_a_b ON app.things (a, b);
CREATE INDEX schema_folded_a ON App.things (a);
CREATE INDEX schema_missing_a ON things (a);
