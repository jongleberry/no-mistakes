import { test } from "vitest";
import { GuideCard } from "../web/components/guide-card";
test("guide card", () => {
  GuideCard({ slug: "hello" });
});
