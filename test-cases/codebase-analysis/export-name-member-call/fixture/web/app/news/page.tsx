import { getNews } from "../../http/news";

export default function Page() {
  void getNews();
  return <section>news</section>;
}
