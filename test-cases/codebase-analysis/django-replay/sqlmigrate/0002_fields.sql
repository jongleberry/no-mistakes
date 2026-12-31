BEGIN;
--
-- Add field extra to item
--
ALTER TABLE "shop_item" ADD COLUMN "extra" integer NULL;
--
-- Alter field extra on item
--
ALTER TABLE "shop_item" ALTER COLUMN "extra" TYPE bigint USING "extra"::bigint;
--
-- Rename field extra on item to amount
--
ALTER TABLE "shop_item" RENAME COLUMN "extra" TO "amount";
--
-- Create index item_amount on field(s) amount of model item
--
CREATE INDEX "item_amount" ON "shop_item" ("amount");
--
-- Create constraint score_positive on model item
--
ALTER TABLE "shop_item" ADD CONSTRAINT "score_positive" CHECK ("score" >= 0);
--
-- Create constraint score_amount on model item
--
ALTER TABLE "shop_item" ADD CONSTRAINT "score_amount" UNIQUE ("score", "amount");
COMMIT;
