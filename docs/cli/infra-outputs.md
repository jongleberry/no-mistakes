# `no-mistakes infra outputs`

A Terraform or OpenTofu module exposes values to its parents. The report pairs
outputs with the modules that consume them.

The JSON and YAML report includes `skipped_files` when the source policy
excludes configured Terraform files. These root-relative paths identify files
that could have supplied additional outputs or consumers.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/infra-outputs.md)
