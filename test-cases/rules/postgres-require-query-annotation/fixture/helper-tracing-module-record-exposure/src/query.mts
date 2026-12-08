import { write } from "@app/db";
import { options } from "./options.mjs";

if (condition) {
  await import("./configure.mjs");
} else {
  await import("./configure.mjs");
  write(({ options }).options.query); // shared initializer exposure
}
