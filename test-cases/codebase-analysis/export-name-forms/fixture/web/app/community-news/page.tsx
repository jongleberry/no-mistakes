import { getCommunityNews } from "../../http/communities";

export default function Page() {
  void getCommunityNews();
  return <section>community-news</section>;
}
