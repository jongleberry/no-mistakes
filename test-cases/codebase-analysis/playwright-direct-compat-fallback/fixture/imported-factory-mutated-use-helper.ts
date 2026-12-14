const use = {};
Object.assign(use, { baseURL: "https://preview.example" });

export function makeConfig() {
  return {
    projects: [{ name: "mutated-use-factory", testDir: "e2e", baseURL: false, use }],
  };
}
