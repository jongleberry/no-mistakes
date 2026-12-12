import { projects } from "./projects";
export default {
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
