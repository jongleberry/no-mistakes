const upstream = ["seed" as const] satisfies string[];
export default {
  name: "lagoon",
  projects: [
    { name: "seed" as const, testDir: "start", testMatch: "**/seed.spec.ts" },
    { name: "bay" satisfies string, testDir: "coast", dependencies: ["seed"] as string[] },
    { name: "leaf", testDir: "delta", dependencies: upstream },
    { name: "sand", testDir: "shore" },
  ],
};
