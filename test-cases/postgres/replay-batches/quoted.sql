CREATE TABLE app."item.v1" (id int);
CREATE TABLE other."item.v1" (id int);
DROP TABLE app."item.v2";
DROP TABLE other."item.v2";
BEGIN;
SET search_path TO missing, app;
ALTER TABLE "item.v1" RENAME TO "item.v2";
ROLLBACK;
