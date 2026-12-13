import configure from "@playwright/test";
const profile = { projects: [{ testDir: "browser" }] };
configure(profile);
export default profile;
