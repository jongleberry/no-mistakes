import { getPushSubscriptions } from "../../http/my-calls";

export default function Page() {
  void getPushSubscriptions();
  return <section>push-calls</section>;
}
