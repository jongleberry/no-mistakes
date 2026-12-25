import { ownIdle } from "../../http/relay";

export default function Page() {
  void ownIdle();
  return <section>idle</section>;
}
