import { BAD_URL, GOOD, REL } from "./edge-hosts";
import { MISSING } from "./missing-hosts";

export function runDeferredEdges(id: string, tail: string) {
  void fetch(`${GOOD}/${id}`);
  void fetch(`${REL}/${id}`);
  void fetch(`${GOOD}${tail}`);
  void fetch(`${BAD_URL}/${id}`);
  void fetch(BAD_URL);
  void fetch(MISSING);
}
