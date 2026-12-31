import { mergeConfig } from "vitest/config";
import { extend } from "./helper";
const shared = ["base.test.ts"];
extend(shared);
export default mergeConfig(
  { test: { include: shared } },
  { test: { projects: [{ test: { name: "a", include: [...shared] } }] } },
);
