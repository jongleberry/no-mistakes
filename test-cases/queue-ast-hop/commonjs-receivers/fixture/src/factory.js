import { api, store } from "./client";
export function getHttp() { return api; }
export function getStore() { return store; }
import axios from "axios";
export const makeClient = () => axios.create();
export const makeMap = () => new Map();
