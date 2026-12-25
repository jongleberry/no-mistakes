import { loadNames } from "../../http/relay";

export default function Page() {
  void loadNames();
  return <section>names</section>;
}
