import { test } from "vitest";
import { UserLink } from "../web/components/user-link";
test("user link", () => {
  UserLink({ user: { id: "1" } });
});
