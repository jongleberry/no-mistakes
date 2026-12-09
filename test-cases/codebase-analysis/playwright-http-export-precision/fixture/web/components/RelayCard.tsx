import { relayedAccount } from "../http/relay";

export function RelayCard() {
  void relayedAccount();
  return <section>RelayCard</section>;
}
