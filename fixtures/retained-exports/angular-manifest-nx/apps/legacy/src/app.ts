import { legacyFlag } from "../../../libs/legacy-env/src/index";
import { packToken } from "../../../libs/ignored-pack/src/index";
export const runLegacy = () => `${legacyFlag}:${packToken}`;
