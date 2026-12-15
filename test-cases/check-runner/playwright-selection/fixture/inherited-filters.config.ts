import { sharedFilters } from "./shared-filters";
export default {
  ...sharedFilters,
  name: "inherited-filters",
  projects: [{ testDir: "browser" }],
};
