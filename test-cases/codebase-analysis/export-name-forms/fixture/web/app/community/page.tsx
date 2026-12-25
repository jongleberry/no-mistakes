import { getCommunity } from "../../http/communities";

export default function Page() {
  void getCommunity();
  return <section>community</section>;
}
