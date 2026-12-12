import { readdirSync } from "node:fs";
import { join } from "node:path";

for (const root of ["assets/migrations/local", "assets/migrations/archived"]) {
  readdirSync(join(import.meta.dirname, root));
  readdirSync(root);
}
for (const root of ["assets/migrations/local", "assets/other"]) {
  readdirSync(join(import.meta.dirname, root));
}
for (const root of ["assets/migrations/local", "assets/migrations/missing"]) {
  readdirSync(join(import.meta.dirname, root));
}
