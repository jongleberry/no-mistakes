import { query, sql } from "@example/db";
import { lookup } from "@demo/lib/fragment";
import { locked, selection } from "@demo/lib";

query(`SELECT * FROM tasks task, LATERAL (${lookup("task.id")}) r`, []);
query(`SELECT * FROM tasks task, LATERAL (${lookup("task.id")}) r FOR UPDATE`, []); // LOCK
query(sql`SELECT * FROM tasks task, LATERAL (`.append(lookup("task.id")).append(sql`) r FOR UPDATE`), []); // LOCK
query(`SELECT * FROM tasks task, LATERAL (${locked("task.id")}) r`, []); // LOCK

export function dynamic(column: string) {
  query(`SELECT * FROM (${locked(column)}) r`, []); // GAP
}
query("SELECT * FROM (" + selection + ") r", []); // LOCK
