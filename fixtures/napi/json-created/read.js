import {createRequire} from "node:module"; const require = createRequire(import.meta.url); export const data = require("./package.json")
