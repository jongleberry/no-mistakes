import { Markdown } from "@/components/markdown";
import { Markdown as Relative } from "../../components/markdown";
import * as UI from "./components/markdown";

export const Page = () => (
  <>
    <Markdown html="x" />
    <Relative html="x" />
    <UI.Markdown html="x" />
  </>
);
