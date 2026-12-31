import axios from "axios";

export function make() {
  const client = axios.create();
  client.interceptors.request.use(auth);
  return client;
}

export const build = () => {
  const client = axios.create();
  client.defaults.timeout = 500;
  return client;
};

export const uncertain = function () {
  const client = axios.create();
  return wrap(client);
};

export function makeStore() {
  const store = new Map();
  store.set("x", 1);
  return store;
}

export let editable = axios.create();
export var legacy = axios.create();
export let replaced = axios.create();
replaced = new Map();

let captured = new Map();
export function makeCaptured() {
  captured = axios.create();
  return captured;
}
