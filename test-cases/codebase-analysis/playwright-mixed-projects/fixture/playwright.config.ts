import { projects } from "./projects";
export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  projects: [
    {
      name: "local",
      testDir: "local",
      baseURL: "https://local.invalid",
      testIdAttribute: "data-local",
    },
    ...projects,
  ],
};
