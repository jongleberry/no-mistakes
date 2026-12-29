import { defineConfig } from "vitest/config"
import { makeAliases } from "./aliases.mjs"
import { coreProjects } from "./core.mjs"
import { dataProjects } from "./data.mjs"

export default defineConfig({
  resolve: { alias: makeAliases() },
  test: {
    projects: [
      ...coreProjects,
      ...dataProjects,
      { extends: true, test: { include: ["digest.test.mts"] } },
    ],
  },
})
