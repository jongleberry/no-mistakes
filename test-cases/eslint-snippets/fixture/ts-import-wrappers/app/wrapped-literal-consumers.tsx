declare const method: string;
declare const id: string;

fetch("/reports", { [("method" as const)!]: method });
fetch("/reports", { [("method" as const)!]: ("POST" as const)! });

const rows = [2, 1];
await rows[("sort" as const)!]();

export const Reports = () => (
  <>
    <script id={("reports-theme" as const)!} dangerouslySetInnerHTML={{ __html: "" }} />
    <script id={id!} dangerouslySetInnerHTML={{ __html: "" }} />
    <Button asChild={`link` as const} data-pw={("open-report" as const)!}>
      <a href="/reports" />
    </Button>
    <Button asChild={`link` as const} data-pw={id!}>
      <a href="/reports" />
    </Button>
  </>
);
