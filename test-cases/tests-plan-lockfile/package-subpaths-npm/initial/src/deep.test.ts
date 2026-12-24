import { inner } from "./outer";

test("deep", async () => {
  const { lazy } = await import("./lazy");
  return [inner, lazy];
});
