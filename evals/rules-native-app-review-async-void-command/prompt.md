---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-native-app, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge (.NET MAUI)

```csharp
public class ProfileViewModel
{
    private readonly IProfileApi _api;
    public ICommand SaveCommand { get; }
    public string DisplayName { get; set; } = "";

    public ProfileViewModel(IProfileApi api)
    {
        _api = api;
        SaveCommand = new Command(async () => await _api.SaveAsync(DisplayName));
    }
}
```
