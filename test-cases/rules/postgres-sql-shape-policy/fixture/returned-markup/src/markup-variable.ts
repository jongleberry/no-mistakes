import { render } from "@example/render";

export function page(document: unknown) {
  const html = `<p>${render(document)}</p>`;
  return html;
}
