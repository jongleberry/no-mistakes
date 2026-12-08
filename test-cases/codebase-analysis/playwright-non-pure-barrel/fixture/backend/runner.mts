import { validateSchema } from "./changed.mts";

export function runMigrations(dir: string): string {
  validateSchema();
  return dir;
}
