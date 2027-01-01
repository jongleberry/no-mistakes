import transport from "axios";
export const api = transport.create();
export const cache = new Map();
export const maybe = flag ? transport.create() : cache;
export const make = () => transport.create();
export function makeCache() { return new Map(); }
