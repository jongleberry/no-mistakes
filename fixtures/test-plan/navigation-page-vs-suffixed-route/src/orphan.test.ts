import { test } from "vitest";
import { OrphanLink } from "../web/components/orphan-link";
test("orphan link", () => {
  OrphanLink({ slug: "hello" });
});
