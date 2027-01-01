import { devices } from "@playwright/test";
export default { testDir: "e2e", use: { ...devices["Desktop Chrome"] } };
