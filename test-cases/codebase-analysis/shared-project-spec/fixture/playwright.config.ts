import { defineConfig } from "@playwright/test";

export default defineConfig({
  projects: [
    { name: "login", testMatch: "**/login.spec.ts" },
    { name: "member", testMatch: "**/shared.spec.ts", dependencies: ["login"] },
    { name: "guest", testMatch: "**/shared.spec.ts" },
    { name: "checkout", testMatch: "**/checkout.spec.ts", dependencies: ["guest"] },
  ],
});
