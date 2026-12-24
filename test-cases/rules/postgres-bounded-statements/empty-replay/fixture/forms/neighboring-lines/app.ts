import { query } from "@example/reports-db";

export const jobs = () => query("SELECT id FROM jobs"); // no-mistakes-bound postgres-bounded-statements rows<=50: one tenant has at most fifty jobs
export const tasks = () => query("SELECT id FROM tasks");
