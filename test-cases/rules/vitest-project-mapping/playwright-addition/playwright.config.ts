declare function additions(mode?: string): { testDir: string }[];
export default { projects: [{ testDir: "e2e" }, ...additions(process.env.MODE)] };
