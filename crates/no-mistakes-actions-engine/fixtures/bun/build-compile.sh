bun build --compile --compile-exec-argv "--smol" --asset assets/data.txt --outfile dist/cli scripts/first.ts scripts/second.ts
bun build --compile scripts/first.ts --windows-title "Demo CLI" --tree-shaking=false scripts/third.ts
bun build --compile --metafile-md=meta.md --disallow-code-generation-from-strings=strict scripts/fourth.ts
bun build --compile --compile-exec-argv
bun build --compile --future scripts/missing.ts
