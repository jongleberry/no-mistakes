import { test } from "vitest";
import { Card } from "../web/components/card";
test("card", () => {
  Card({ slug: "hello" });
});
