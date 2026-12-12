CREATE TABLE jobs ("user" text, "current_schema" text);
CREATE VIEW quoted_user AS SELECT "user" FROM jobs;
CREATE VIEW bare_user AS SELECT user FROM jobs;
CREATE VIEW quoted_schema AS SELECT jobs.current_schema FROM jobs;
CREATE VIEW bare_schema AS SELECT CURRENT_SCHEMA FROM jobs;
CREATE VIEW sort_keyword AS SELECT "current_schema" FROM jobs ORDER BY current_schema;
