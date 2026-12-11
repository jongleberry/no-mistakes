import { globSync } from "glob";
import { resolve } from "node:path";

const pattern = resolve(import.meta.dirname, "assets/migrations/*.sql");
globSync(pattern);
globSync(pattern, { cwd: "src" });
globSync(pattern, { root: resolve(import.meta.dirname, "src") });
globSync(pattern, { ...JSON.parse("{}") });
globSync("assets/migrations/*.sql", {
  cwd: import.meta.dirname,
  root: resolve(import.meta.dirname, "src"),
});
globSync(pattern, undefined);
globSync(pattern, { root: undefined });
