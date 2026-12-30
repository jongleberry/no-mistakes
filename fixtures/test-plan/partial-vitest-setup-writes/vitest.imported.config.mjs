import { setup } from "./list.mjs";
import { add } from "./add.mjs";
add(setup);
export default { test: { setupFiles: setup } };
