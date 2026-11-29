import { test } from "vitest";

{
  const alias = test;
  alias.sequential("case", () => {});
}
