import { projects } from "./imported-read-only-projects";

export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  projects,
};
