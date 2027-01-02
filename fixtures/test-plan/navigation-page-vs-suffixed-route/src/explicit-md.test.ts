import { test } from "vitest";
import { ExplicitMdLink } from "../web/components/explicit-md-link";
test("explicit md link", () => {
  ExplicitMdLink({ slug: "hello" });
});
