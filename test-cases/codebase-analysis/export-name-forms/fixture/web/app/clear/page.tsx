import { clearVote } from "../../http/elections";

export default function Page() {
  void clearVote();
  return <section>clear</section>;
}
