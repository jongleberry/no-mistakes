import * as relay from "../../http/relay";

export default function Page() {
  void relay.loadNames();
  return <section>names</section>;
}
