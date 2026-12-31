BEGIN;
--
-- Remove constraint score_amount from model item
--
ALTER TABLE "shop_item" DROP CONSTRAINT "score_amount";
--
-- Remove index item_amount from item
--
DROP INDEX IF EXISTS "item_amount";
--
-- Remove field amount from item
--
ALTER TABLE "shop_item" DROP COLUMN "amount" CASCADE;
--
-- Raw SQL operation
--
CREATE INDEX duplicate_score ON shop_item (score);
COMMIT;
