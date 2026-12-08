import { refresh } from "../../backend/migrate.mts";

export function setupFixtures(): string {
  return refresh();
}
