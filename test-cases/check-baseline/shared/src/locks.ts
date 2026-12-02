import { execute } from "@example/db";

execute("SELECT id FROM orders WHERE id = ANY($1 FOR UPDATE");
execute("SELECT id FROM orders WHERE id = ANY($1) FOR UPDATE");
