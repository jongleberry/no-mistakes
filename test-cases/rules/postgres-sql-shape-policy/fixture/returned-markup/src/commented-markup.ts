import { render } from "@example/render";

export function page(document: unknown) {
  return `  -- layout
    /* body */ <p>${render(document)}</p>`;
}
