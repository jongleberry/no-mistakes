import { query } from "@example/db";

query("/* plan-scenario: example */ SELECT DISTINCT id FROM items");
query("SELECT id FROM items");
