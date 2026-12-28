import { load } from "./lazy";
export function wrapper() { return load(); }
export function other() { return wrapper(); }
