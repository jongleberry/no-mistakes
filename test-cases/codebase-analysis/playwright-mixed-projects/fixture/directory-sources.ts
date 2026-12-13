export const desktopOptions = { testDir: "desktop" };
export const browserProject = { testDir: "browser" };
export const defaults = { retries: 2 };
export const dynamic = { testDir: getDirectory() };
export const filtered = { testDir: "desktop", testMatch: [], testIgnore: "**/skip/**" };
