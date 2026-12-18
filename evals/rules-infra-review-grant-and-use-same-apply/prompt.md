---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-infra, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this terraform before i apply it to prod

```hcl
resource "aws_iam_role_policy" "migrator_secrets" {
  role = aws_iam_role.migrator.id
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect   = "Allow"
      Action   = ["secretsmanager:GetSecretValue"]
      Resource = aws_secretsmanager_secret.db.arn
    }]
  })
}

resource "aws_lambda_invocation" "run_migrations" {
  function_name = aws_lambda_function.migrator.function_name
  input         = jsonencode({ target = "latest" })
  depends_on    = [aws_iam_role_policy.migrator_secrets]
}
```
