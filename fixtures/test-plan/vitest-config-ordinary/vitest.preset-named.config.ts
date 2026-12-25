import { createConfig } from "@acme/vitest-config";

const options = { environment: "jsdom", testTimeout: 10_000 };

const config = createConfig(options);

export default config;
