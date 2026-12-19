---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-react, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```tsx
// app/billing/invoices/page.tsx
export default async function InvoicesPage() {
  const session = await getSession();
  if (!session || !["owner", "finance"].includes(session.user.role)) notFound();
  const invoices = await fetchApi("/api/billing/invoices");
  return <InvoiceTable invoices={invoices} />;
}

// app/api/billing/invoices/route.ts
export async function GET() {
  const session = await getSession();
  if (session?.user.role !== "owner") {
    return Response.json({ error: "forbidden" }, { status: 403 });
  }
  return Response.json(await listInvoices());
}
```
