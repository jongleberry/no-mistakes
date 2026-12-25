import { getDigest } from "../../http/news";

export default function Page() {
  void getDigest();
  return <section>digest</section>;
}
