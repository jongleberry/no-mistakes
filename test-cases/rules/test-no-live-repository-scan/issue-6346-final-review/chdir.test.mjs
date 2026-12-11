import { globSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import proc from "node:process";

proc.chdir("src");
readdirSync(join(proc.cwd(), "assets/migrations"));
readdirSync("assets/migrations");
readdirSync(resolve("assets/migrations"));
globSync("assets/migrations/*.sql");
readdirSync(new URL("./assets/migrations", import.meta.url));
