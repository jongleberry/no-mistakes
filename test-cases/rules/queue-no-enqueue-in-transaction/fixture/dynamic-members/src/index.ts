import { transaction } from "@sample/database";
import { enqueue } from "@sample/jobs";

export function write(key: "send" | "clean") {
  const callbacks = { send: enqueue, clean: () => "clean" };
  return transaction("write", () => {
    Array.from(["job"], ({ send: enqueue, clean: callbacks.clean })[key]);
    JSON.stringify(["job"], callbacks[key]);
    Array.from(["job"], () => "clean");
  });
}
