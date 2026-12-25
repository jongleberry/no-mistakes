import { defineConfig, devices } from "@playwright/test";
import { devices as ownDevices } from "./own-devices";

const deviceName = process.env.DEVICE ?? "Desktop Chrome";
const phone = devices["iPhone 13"];
const tablet = { ...devices["iPad Mini"], colorScheme: "dark" as const };

function makeUse() {
  return { baseURL: "http://localhost:4000", testIdAttribute: "data-own" };
}

export default defineConfig({
  testDir: "./e2e",
  use: { baseURL: "http://localhost:3000", testIdAttribute: "data-cy", ...devices["Desktop Chrome"] },
  projects: [
    { name: "spread", use: { ...devices["Desktop Chrome"] } },
    { name: "direct", use: devices["Desktop Firefox"] },
    { name: "static-member", use: { ...devices.iPhone } },
    { name: "constant", use: { ...phone } },
    { name: "constant-object", use: tablet },
    { name: "cast", use: { ...(devices["Pixel 7"] as object) } },
    { name: "computed-name", use: { ...devices[deviceName] } },
    { name: "conditional", use: { ...(process.env.CI ? devices["Desktop Chrome"] : {}) } },
    { name: "launch-options", use: { ...(process.env.CI ? { launchOptions: { slowMo: 50, args: ["--mute-audio"] } } : {}) } },
    { name: "own-before", use: { baseURL: "http://localhost:4000", testIdAttribute: "data-own", ...devices["Desktop Safari"] } },
    { name: "own-after", use: { ...devices["Desktop Safari"], baseURL: "http://localhost:4000", testIdAttribute: "data-own" } },
    { name: "own-in-condition", use: { ...(process.env.CI ? { baseURL: "http://localhost:4000", testIdAttribute: "data-own" } : {}) } },
    { name: "own-devices", use: { ...ownDevices["Kiosk"] } },
    { name: "whole-registry", use: { ...devices } },
    { name: "descriptor-field", use: { ...devices["Desktop Chrome"].viewport } },
    { name: "factory", use: { ...makeUse() } },
    { name: "factory-value", use: { ...(process.env.CI ? { launchOptions: makeUse() } : {}) } },
    { name: "computed-key", use: { ...(process.env.CI ? { launchOptions: { [deviceName]: 1 } } : {}) } },
    { name: "computed-spread-key", use: { ...(process.env.CI ? { [deviceName]: 1 } : {}) } },
  ],
});
