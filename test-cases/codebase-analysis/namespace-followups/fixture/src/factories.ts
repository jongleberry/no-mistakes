import axios from "axios";
import { api, store } from "./client";
export function imported() { return api; }
export function ordinary() { return store; }
export const wrapped = () => wrap(axios.create());
export const block = () => { return wrap(axios.create()); };
export const collection = () => wrap(new Map());
export const make = () => axios.create();
export function shadow(api: Map<string, string>) { return api; }
export const forwarded = () => api;
export const hidden = (api: Map<string, string>) => api;
export const delayed = () => () => axios.create();
