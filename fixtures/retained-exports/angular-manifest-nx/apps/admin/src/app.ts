import { adminMode } from "../../../libs/admin-env/src/index";
import { wbMode } from "../../../libs/wb-env/src/index";
export const runAdmin = () => `${adminMode}:${wbMode}`;
