import shared, { createConfig } from "@acme/vitest-config";
import { mergeConfig } from "vitest/config";

export default mergeConfig(createConfig({ environment: "jsdom" }), shared);
