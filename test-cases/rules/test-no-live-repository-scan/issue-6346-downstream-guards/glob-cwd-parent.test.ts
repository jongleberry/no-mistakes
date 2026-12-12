import { globSync } from "tinyglobby";
import { join } from "node:path";

function scan(root: string, subdir: string) {
  return globSync(["**/*.json"], { cwd: join(root, subdir) });
}

scan(join(import.meta.dirname, "fixtures"), "..");
