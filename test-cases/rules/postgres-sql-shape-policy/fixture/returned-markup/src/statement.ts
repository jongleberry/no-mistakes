import { render } from "@example/render";

export function page(document: unknown) {
  return `SELECT id FROM jobs ${render(document)}`;
}
