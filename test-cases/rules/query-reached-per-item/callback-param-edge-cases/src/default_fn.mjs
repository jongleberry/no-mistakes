import { writeRow } from "./sink.mjs";

export default function defaultWrite(row) {
  return writeRow(row);
}
