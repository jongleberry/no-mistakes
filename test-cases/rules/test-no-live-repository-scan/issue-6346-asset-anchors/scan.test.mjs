import { readdirSync } from "node:fs";
import { join } from "node:path";

function scan(process) {
  readdirSync(join(process.cwd(), "assets/migrations"));
}

scan({ cwd: () => "tests" });
readdirSync(join(process.cwd(), "assets/migrations"));
