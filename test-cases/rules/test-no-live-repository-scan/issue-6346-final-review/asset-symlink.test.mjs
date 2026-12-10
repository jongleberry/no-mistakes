import { globSync, readdirSync } from "node:fs";

readdirSync(new URL("./assets/migrations/current", import.meta.url));
globSync("assets/migrations/current/*.sql", { cwd: import.meta.dirname });
readdirSync(new URL("./assets/migrations", import.meta.url));
globSync("assets/migrations/*.sql", { cwd: import.meta.dirname });
globSync("assets/migrations/**/*.sql", { cwd: import.meta.dirname, followSymlinks: true });
globSync("assets/migrations/*/*.sql", { cwd: import.meta.dirname });
globSync("assets/migrations/**", { cwd: import.meta.dirname, followSymlinks: true });
globSync("assets/migrations/**.sql", { cwd: import.meta.dirname, followSymlinks: true });
