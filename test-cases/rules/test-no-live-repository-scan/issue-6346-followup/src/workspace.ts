import { globSync } from "tinyglobby";
export function totalMatches(checkout: string, selection: string) {
  return globSync(selection, { cwd: checkout }).length;
}
