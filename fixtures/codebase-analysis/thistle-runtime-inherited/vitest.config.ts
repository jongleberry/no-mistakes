export default { test: { projects: [
  { extends: "./shared.ts", resolve: { alias: { "@other": "./other.ts" } }, test: { include: ["meadow.test.ts"] } },
] } };
