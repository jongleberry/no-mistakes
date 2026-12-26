import { digest } from "./enqueue";

export async function sendExtra() {
  await digest.add("open-defaults-third", {});
}
