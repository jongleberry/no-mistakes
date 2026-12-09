import { getNsData } from "../http/ns";

export function NsDataCard() {
  void getNsData();
  return <section>NsDataCard</section>;
}
