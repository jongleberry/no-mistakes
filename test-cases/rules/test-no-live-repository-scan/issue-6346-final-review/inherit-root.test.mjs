import { globSync } from "glob";
import { resolve } from "node:path";

const pattern = resolve("assets/migrations/*.sql");
globSync(pattern);
globSync(pattern, { cwd: "src" });
globSync(pattern, { root: resolve("src") });
globSync(pattern, { ...JSON.parse("{}") });
globSync("assets/migrations/*.sql", { root: resolve("src") });
globSync(pattern, undefined);
globSync(pattern, { root: undefined });
