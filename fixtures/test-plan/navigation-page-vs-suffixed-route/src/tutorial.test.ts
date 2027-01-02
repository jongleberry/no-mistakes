import { test } from "vitest";
import { TutorialLink } from "../web/components/tutorial-link";
test("tutorial link", () => {
  TutorialLink({ slug: "hello" });
});
