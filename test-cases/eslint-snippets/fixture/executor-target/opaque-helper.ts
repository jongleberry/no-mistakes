import type { QueryExecutor } from "@example/db";

export function erased(run: QueryExecutor & any) { run("SELECT 1"); }
export function uncertain(run: unknown & QueryExecutor) { run("SELECT 1"); }
export function impossible(run: Readonly<QueryExecutor & (never)>) { run("SELECT 1"); }
export function supplied(options: { query: QueryExecutor & any }) { options.query("SELECT 1"); }
type Hidden = unknown;
export function indirect(run: QueryExecutor & Hidden) { run("SELECT 1"); }
type Identity<T> = T;
export function substituted(run: QueryExecutor & Identity<any>) { run("SELECT 1"); }
import type { ImportedOpaque } from "../postgres-scoped/opaque-types";
export function imported(run: QueryExecutor & ImportedOpaque) { run("SELECT 1"); }
