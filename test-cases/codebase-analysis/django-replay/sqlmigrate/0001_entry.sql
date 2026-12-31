BEGIN;
--
-- Create model Entry
--
CREATE TABLE "shop_entry" ("id" integer NOT NULL PRIMARY KEY, "slug" varchar(50) NOT NULL, "owner_id" integer NOT NULL);
--
-- Alter unique_together for entry (1 constraint(s))
--
ALTER TABLE "shop_entry" ADD CONSTRAINT "shop_entry_owner_id_slug_6558e2ad_uniq" UNIQUE ("owner_id", "slug");
--
-- Change Meta options on entry
--
-- (no-op)
--
-- Raw Python operation
--
-- THIS OPERATION CANNOT BE WRITTEN AS SQL
ALTER TABLE "shop_entry" ADD CONSTRAINT "shop_entry_owner_id_5882e497_fk_members_id" FOREIGN KEY ("owner_id") REFERENCES "members" ("id") DEFERRABLE INITIALLY DEFERRED;
CREATE INDEX "shop_entry_slug_98139f34" ON "shop_entry" ("slug");
CREATE INDEX "shop_entry_slug_98139f34_like" ON "shop_entry" ("slug" varchar_pattern_ops);
CREATE INDEX "shop_entry_owner_id_5882e497" ON "shop_entry" ("owner_id");
COMMIT;
