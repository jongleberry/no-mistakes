import { query } from "@example/db"
query("/* plan-scenario: app-id */ SELECT DISTINCT id FROM items")
query("/* plan-scenario: shared-id */ SELECT DISTINCT id FROM items")
