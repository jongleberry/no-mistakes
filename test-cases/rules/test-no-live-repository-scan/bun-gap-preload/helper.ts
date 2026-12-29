import { scan } from "./scan";
function nested() { return scan(); }
export function run() { return nested(); }
