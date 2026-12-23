import { render } from "@example/render";

export function page(document: unknown) {
  return `<p>${render(document)}</p>` as string;
}
