import { refresh } from "./refresh.mts";
import { runMigrations } from "./runner.mts";

const currentDir = "backend";

function logBanner(): string {
  return currentDir;
}

if (process.env.RUN_MIGRATIONS === "1") {
  logBanner();
}

export { refresh, runMigrations };
