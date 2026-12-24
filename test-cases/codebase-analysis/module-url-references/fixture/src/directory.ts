import { fileURLToPath } from "node:url";

export const here = fileURLToPath(new URL(".", import.meta.url));
export const parent = fileURLToPath(new URL("..", import.meta.url));
export const icons = fileURLToPath(new URL("./icons/", import.meta.url));
export const iconDirectory = fileURLToPath(new URL("./icons", import.meta.url));
