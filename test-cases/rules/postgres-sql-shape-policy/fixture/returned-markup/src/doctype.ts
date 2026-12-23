import { render } from "@example/render";

export function page(document: unknown) {
  return `<!doctype html>${render(document)}`;
}
