import { getUnrelated } from "../http/totals";

export function UnrelatedCard() {
  void getUnrelated();
  return <section>UnrelatedCard</section>;
}
