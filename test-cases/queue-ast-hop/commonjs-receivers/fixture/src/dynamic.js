import { jobs, sets } from "./namespaces";
export function dispatch(name) {
  jobs[name].add("unknown", {});
  sets[name].add("quiet");
}
