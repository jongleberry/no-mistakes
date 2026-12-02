import { test } from "vitest";

{
  const alias = test;
  alias.sequential("case", () => {});
}

{
  let { test: run } = require("vitest");
  run.sequential("stable block destructure", () => {});
}
