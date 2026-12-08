import { write } from "@app/db";
import { options } from "./options.mjs";

if (condition) {
  await import("./configure.mjs");
} else {
  write(({ options }).options.query); // unloaded module control
}
