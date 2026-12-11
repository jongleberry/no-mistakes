import { globSync } from "node:fs";

globSync(["assets/migrations/*.sql", "assets/migrations/*.json"], { cwd: import.meta.dirname });
globSync(["assets/migrations/*.sql", "src/*.ts"], { cwd: import.meta.dirname });
