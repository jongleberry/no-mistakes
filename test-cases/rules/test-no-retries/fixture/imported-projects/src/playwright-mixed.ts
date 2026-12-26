import { buildBrowser } from "./helpers";
export const mixedBrowsers = [
  { name: "desktop", retries: 0 },
  buildBrowser("tablet"),
];
