import { read } from "@example/db";
import type { QueryExecutor } from "@example/db";
type Decorated = QueryExecutor & { label?: string };
function decorated(options: { query: Decorated }) { options.query("SELECT 1"); }
function wrapped(options: { query: Readonly<QueryExecutor & { label?: string }> }) { options.query("SELECT 1"); }
function unrelatedBox(options: { query: Array<QueryExecutor> }) {}
decorated({ query: read });
wrapped({ query: read });
unrelatedBox({ query: read });
