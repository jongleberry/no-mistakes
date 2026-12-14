const key = (globalThis as { envKey?: string }).envKey as string;

export default {
  [key]: { testDir: "browser" },
};
