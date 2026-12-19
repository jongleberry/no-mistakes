import { query } from "@example/db";

query("/* plan-scenario: wrapped-alpha */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: wrapped-beta */ SELECT DISTINCT id FROM items");
