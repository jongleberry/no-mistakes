import { loadNames } from "../../http";

export default function Page() {
  void loadNames();
  return <section>names</section>;
}
