import { readPool, query } from "db";
readPool("SELECT id FROM orders FOR UPDATE");
query("SELECT id FROM items FOR UPDATE");
