import { castVote } from "../../http/elections";

export default function Page() {
  void castVote();
  return <section>cast</section>;
}
