import { globSync } from "node:fs";

// Run with node --test ../runner-cwd.test.mjs from src/.
globSync("assets/migrations/*.sql");
globSync("assets/migrations/*.sql", { cwd: import.meta.dirname });
