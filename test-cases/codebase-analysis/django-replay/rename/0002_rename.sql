BEGIN;
--
-- Rename field code on renamed to number
--
ALTER TABLE "shop_renamed" RENAME COLUMN "code" TO "number";
COMMIT;
