import { read } from "@example/db";

export const trim = (id: string) => id.trim();
export default function (id: string) {
  return read(id);
}
