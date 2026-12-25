import { type PlaywrightTestConfig } from "@playwright/test";

// The count stays reported, and the change is unanalyzable.
const config: PlaywrightTestConfig = { retries: 2 };
config.workers = 4;

export default config;
