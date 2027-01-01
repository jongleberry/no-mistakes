import { visit } from "atlas-tools";

export async function cruise(tab) {
  await visit(tab, "/private");
}
