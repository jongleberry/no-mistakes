const directory = "mobile";
function defaults() { return { retries: 1 }; }
export default { ...defaults(), projects: [{ testDir: directory }] };
