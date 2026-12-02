import { query } from "@example/db";

query("SELECT * FROM pg_catalog.pg_inherits");
query("SELECT inhrelid FROM pg_catalog.pg_inherits");
