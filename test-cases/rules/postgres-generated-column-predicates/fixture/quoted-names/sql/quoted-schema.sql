CREATE TABLE "Orders" ("ID" uuid PRIMARY KEY, "CreatedAt" timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp("ID")) STORED);
CREATE TABLE public."QualifiedOrders" ("ID" uuid PRIMARY KEY, "CreatedAt" timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp("ID")) STORED);
