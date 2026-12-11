import { getStamps } from "../../http/stamps";

export default function Page() {
  void getStamps();
  return <section>Stamps</section>;
}
