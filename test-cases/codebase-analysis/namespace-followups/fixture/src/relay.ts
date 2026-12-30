import { api } from "./result";
import { make, ordinary } from "./factories";
export function getWrapped() { return api; }
export function relay() { return make(); }
export function relayMap() { return ordinary(); }
