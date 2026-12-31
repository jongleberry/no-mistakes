BEGIN;
--
-- Rename model Temporary to Old
--
ALTER TABLE "shop_temporary" RENAME TO "shop_old";
--
-- Delete model Old
--
DROP TABLE "shop_old" CASCADE;
COMMIT;
