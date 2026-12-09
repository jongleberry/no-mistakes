import { getChainBase } from "../http/chain";

export function ChainBaseCard() {
  void getChainBase();
  return <section>ChainBaseCard</section>;
}
