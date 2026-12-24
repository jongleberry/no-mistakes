import { URL } from "node:url";

export const logo = new URL("./logo.svg", import.meta.url).href;
