import { query } from "@example/db";
query(runtimeSql);
query("INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING");
