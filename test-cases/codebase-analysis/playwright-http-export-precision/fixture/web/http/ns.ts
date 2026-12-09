import { serverApi } from "./client";

export function getNsData() {
  return Promise.resolve([]);
}

namespace Startup {
  export function getNsData() {
    return serverApi.get("/v1/ns");
  }
}

export function loadNs() {
  return Startup.getNsData();
}
