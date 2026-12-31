import { createTransformer as build } from "babel-jest";
const make = build;
export default make({ configFile: "./own.json" });
