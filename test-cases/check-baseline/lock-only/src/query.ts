import { execute } from "@example/db";

execute("SELECT id FROM orders WHERE id IN ( FOR UPDATE");
