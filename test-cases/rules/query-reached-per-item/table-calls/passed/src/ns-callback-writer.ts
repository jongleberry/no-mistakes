import * as state from "./ns-callback-state";

export function configureRetries() {
  state.settings.retries = 2;
  state.settings.http.retries = 2;
}

export function configureDynamicRetries(section: "settings") {
  state[section].retries = 2;
}
