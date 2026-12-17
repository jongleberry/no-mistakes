import { query } from "@example/db";

query("SELECT DISTINCT id FROM items");
query("SELECT DISTINCT /* plan-scenario: example */ id FROM items");
