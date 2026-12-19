import { query } from "@example/db";

query("/* plan-scenario: bare-alpha */ SELECT DISTINCT id FROM items");
query("/* plan-scenario: bare-beta */ SELECT DISTINCT id FROM items");
