// no-mistakes-disable-file postgres-lock-written-rows-only
import { query } from "@example/db";

await query("/* lockFileSuppressed */ SELECT 1");
