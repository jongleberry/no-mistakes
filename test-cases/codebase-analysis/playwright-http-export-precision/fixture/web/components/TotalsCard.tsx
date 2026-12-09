import { getTotals } from "../http/totals";

export function TotalsCard() {
  void getTotals();
  return <section>TotalsCard</section>;
}
