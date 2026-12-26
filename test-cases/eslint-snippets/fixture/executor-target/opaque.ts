import { read, type QueryExecutor } from "@example/db";
import { erased, uncertain, impossible, indirect, imported, substituted, supplied } from "./opaque-helper";

function local(run: QueryExecutor & any) { run("SELECT 1"); }
function nested(run: Readonly<unknown & QueryExecutor>) { run("SELECT 1"); }
function empty(run: (QueryExecutor & {}) & never) { run("SELECT 1"); }
local(read);
nested(read);
empty(read);
erased(read);
uncertain(read);
impossible(read);
function inline({ query }: { query: QueryExecutor & unknown }) { query("SELECT 1"); }
function member(options: { query: never & QueryExecutor }) { options.query("SELECT 1"); }
inline({ query: read });
member({ query: read });
supplied({ query: read });
function overlap({ query }: { query: QueryExecutor } & { query: any }) { query("SELECT 1"); }
overlap({ query: read });
type Opaque = any;
function aliased(run: QueryExecutor & Opaque) { run("SELECT 1"); }
aliased(read);
indirect(read);
imported(read);
substituted(read);
function override(client: QueryExecutor & { query: any }) { client.query("SELECT 1"); }
override(read);
