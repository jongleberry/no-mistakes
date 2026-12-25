import { getSharedAlpha } from "../../http/shared-loader";

export default function Page() {
  void getSharedAlpha();
  return <section>shared-alpha</section>;
}
