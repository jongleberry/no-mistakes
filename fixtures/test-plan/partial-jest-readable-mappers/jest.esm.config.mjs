import { pathsToModuleNameMapper } from "ts-jest";
import settings from "./config/tsconfig.json" with { type: "json" };
export default { moduleNameMapper: pathsToModuleNameMapper(settings.compilerOptions.paths, { prefix: "<rootDir>/src/" }) };
