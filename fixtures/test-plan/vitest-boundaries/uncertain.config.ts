export default { test: { projects: [
  { test: { name: "local", include: ["src/**/*.@(test|spec).ts"], exclude: ["**/*.test.ts"] } },
] } }
