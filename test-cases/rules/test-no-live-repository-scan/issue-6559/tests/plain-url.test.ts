import { globSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { globSync as packageGlobSync } from "glob";
import { dirname, normalize, resolve } from "node:path";

globSync(join(fileURLToPath(dirname(import.meta.url)), "fixtures/*.json"));
globSync([join(fileURLToPath(dirname(import.meta.url)), "fixtures/*.json")]);
globSync(resolve(fileURLToPath(new URL("./%5Bab%5D/", import.meta.url)), "fixtures/*.json"));
packageGlobSync("fixtures", { cwd: realpathSync("."), matchBase: true });
packageGlobSync("fixtures", { cwd: join(realpathSync("."), "fixtures"), matchBase: true });
globSync(resolve(fileURLToPath(new URL("./data/?v=1", import.meta.url)), "fixtures/*.json"));
packageGlobSync(normalize("fixtures/"), { matchBase: true });
