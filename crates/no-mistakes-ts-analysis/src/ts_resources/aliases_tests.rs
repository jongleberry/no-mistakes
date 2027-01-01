use super::tests::facts;
use super::ResourceCallKind;

#[test]
fn vite_alias_replacements_suppress_module_url_without_affecting_reads_or_workers() {
    let result = facts(
        r#"
        import { readFileSync } from 'node:fs';
        import { fileURLToPath } from 'node:url';
        import { mergeConfig } from 'vite';
        export const entry = {
            find: '@/card',
            replacement: fileURLToPath(new URL('../mocks/card.tsx', import.meta.url)),
        };
        export const regexEntry = {
            find: /^@\/banner$/,
            replacement: new URL('../mocks/banner.tsx', import.meta.url).pathname,
        };
        export const config = {
            resolve: {
                alias: {
                    '@/panel': fileURLToPath(new URL('../mocks/panel.tsx', import.meta.url)),
                    '@/note': new URL('../mocks/note.tsx', import.meta.url).pathname,
                },
            },
        };
        export const merged = mergeConfig(config, {
            resolve: {
                alias: {
                    '@/tag': fileURLToPath(new URL('../mocks/tag.tsx', import.meta.url)),
                },
            },
        });
        export function viteFinal(cfg: { resolve: { alias: Record<string, string> } }) {
            cfg.resolve.alias = {
                '@/chip': fileURLToPath(new URL('../mocks/chip.tsx', import.meta.url)),
                '@/pill': new URL('../mocks/pill.tsx', import.meta.url).pathname,
            };
            return cfg;
        }
        export const standalone = fileURLToPath(new URL('./data.json', import.meta.url));
        export const standalonePathname = new URL('./meta.json', import.meta.url).pathname;
        export const read = readFileSync(fileURLToPath(new URL('./theme.json', import.meta.url)));
        export const worker = new Worker(new URL('./worker.ts', import.meta.url));
        "#,
    );
    let actual: Vec<_> = result
        .calls
        .iter()
        .map(|call| (call.kind, call.path.value.as_str()))
        .collect();
    assert_eq!(
        actual,
        [
            (ResourceCallKind::ModuleUrl, "./data.json"),
            (ResourceCallKind::ModuleUrl, "./meta.json"),
            (ResourceCallKind::ReadFileSync, "./theme.json"),
            (ResourceCallKind::WorkerUrl, "./worker.ts"),
        ]
    );
}
