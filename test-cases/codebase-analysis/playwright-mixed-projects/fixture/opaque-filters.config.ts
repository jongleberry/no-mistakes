import { filtered } from "./directory-sources";
export default { ...filtered, ...getOptions(), projects: [{ testDir: "desktop" }] };
