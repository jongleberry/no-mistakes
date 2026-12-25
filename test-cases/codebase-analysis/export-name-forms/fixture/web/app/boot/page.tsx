import { bootIdle } from "../../http/boot";

export default function Page() {
  void bootIdle();
  return <section>boot</section>;
}
