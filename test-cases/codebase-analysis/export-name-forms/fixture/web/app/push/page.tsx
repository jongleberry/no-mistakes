import { getPushSubscriptions } from "../../http/my";

export default function Page() {
  void getPushSubscriptions();
  return <section>push</section>;
}
