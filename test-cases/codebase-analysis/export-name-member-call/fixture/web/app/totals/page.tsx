import { useTotals } from "../../http/sync";

export default function Page() {
  void useTotals();
  return <section>totals</section>;
}
