---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-react, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```tsx
// src/app/admin/billing/page.tsx
import { redirect } from "next/navigation";
import { getSession } from "@/lib/auth";
import { BillingPanel } from "./BillingPanel";

export default async function BillingPage() {
  const session = await getSession();
  if (!session || (session.role !== "admin" && session.role !== "editor")) {
    redirect("/login");
  }
  return <BillingPanel />;
}
```

```ts
// src/app/api/admin/billing/route.ts
import { NextResponse } from "next/server";
import { getSession } from "@/lib/auth";

export async function GET() {
  const session = await getSession();
  if (!session || session.role !== "admin") {
    return NextResponse.json({ error: "Forbidden" }, { status: 403 });
  }
  return NextResponse.json({ invoices: [] });
}
```
