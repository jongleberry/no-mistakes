import { Markdown } from "@/components/markdown";
import { Markdown as Other } from "@/components/markdown-preview";
import { Plain } from "../../components/markdown";
import type { Markdown as MarkdownType } from "../components/markdown";
import { Markdown as Barrel } from "@/components";

function Local(props: { html: string }) {
  return <p>{props.html}</p>;
}

export const Page = () => (
  <>
    <Markdown html="x" lang="en" />
    <Other html="x" />
    <Plain />
    <Barrel html="x" />
    <Local html="x" />
  </>
);
