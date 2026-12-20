import { NAMES, PUBLIC, PUBLIC_COPY } from "./shared";

export function configure() {
  PUBLIC_COPY[0].column = "a_id";
  PUBLIC[0].column = "a_id";
  NAMES[0] = "a_id";
}
