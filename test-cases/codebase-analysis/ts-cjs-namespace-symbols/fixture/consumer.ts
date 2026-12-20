const { usedFn } = require("./cjs-obj");
import { Api, overloaded } from "./ns-and-overloads";

export const result = [usedFn(), Api.version, overloaded("a")];
