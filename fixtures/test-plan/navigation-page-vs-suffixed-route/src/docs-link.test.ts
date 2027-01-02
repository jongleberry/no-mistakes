import { test } from "vitest";
import { DocsLink } from "../web/components/docs-link";
test("docs link", () => {
  DocsLink({ slug: "intro" });
});
