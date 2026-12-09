import { loadNs } from "../http/ns";

export function NsLoadCard() {
  void loadNs();
  return <section>NsLoadCard</section>;
}
