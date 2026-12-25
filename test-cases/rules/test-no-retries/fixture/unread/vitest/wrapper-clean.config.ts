import { mergeConfig } from "vitest/config";
import { withDefaults } from "../src/make";

export default mergeConfig(withDefaults({}), { test: { retry: 0 } });
