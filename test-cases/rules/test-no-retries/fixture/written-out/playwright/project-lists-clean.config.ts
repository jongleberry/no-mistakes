import { defineConfig } from "@playwright/test";

const desktop = [{ name: "desktop" }];

function phones() {
  return [{ name: "phone", retries: 0 }];
}

export default defineConfig({
  projects: desktop
    .concat(phones())
    .filter((project) => project.name !== process.env.SKIP),
});
