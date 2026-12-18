---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-native-app, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. the API returns
`{ items: [...], nextCursor: string | null }` and can return
fewer than `limit` items on a page that is not the last.

```swift
@MainActor
final class InboxModel: ObservableObject {
    @Published var items: [Message] = []
    @Published var hasMore = true
    private var cursor: String?

    func loadMore() async throws {
        guard hasMore else { return }
        let page = try await api.inbox(limit: 50, cursor: cursor)
        items += page.items
        cursor = page.nextCursor
        hasMore = page.items.count == 50
    }
}
```
