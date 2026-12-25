import { getSharedBeta } from "../../http/shared-loader";

export default function Page() {
  void getSharedBeta();
  return <section>shared-beta</section>;
}
