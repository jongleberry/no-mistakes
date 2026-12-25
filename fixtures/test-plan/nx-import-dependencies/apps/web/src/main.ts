import { button } from "@acme/ui";
import type { Theme } from "@acme/types";

export async function render(theme: Theme): Promise<string> {
  const { chart } = await import("@acme/lazy");
  return `${theme.name}:${button()}:${chart()}`;
}
