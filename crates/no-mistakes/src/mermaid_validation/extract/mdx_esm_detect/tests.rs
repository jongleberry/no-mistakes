use super::looks_like_clear_mdx_esm;

#[test]
fn distinguishes_clear_esm_declarations_from_prose() {
    for esm in [
        "export const ratios = [",
        "  export let count = 1",
        "export var x = 1",
        "export function render() {}",
        "export async function load() {}",
        "export class Box {}",
        "export { a, b }",
        "export{a}",
        "export * from './x'",
        "export* from './x'",
        "export default\n  String.raw`x`",
        "export default {",
        "import { Chart } from './Chart'",
        "import{Chart} from './Chart'",
        "import * as Charts from './charts'",
        "import './styles.css'",
        "import Chart from './Chart'",
    ] {
        assert!(looks_like_clear_mdx_esm(esm, 0..esm.len()), "{esm:?}");
    }
    for prose in [
        "Ordinary CommonMark prose can contain an unmatched { brace.",
        "export:",
        "export data as CSV.",
        "export default settings as JSON.",
        "import diagrams from the build output.",
        "import-export notes",
        "    export const indented = 1",
        "\texport const tabbed = 1",
        "Example prose:\nexport const afterProse = [",
    ] {
        assert!(
            !looks_like_clear_mdx_esm(prose, 0..prose.len()),
            "{prose:?}"
        );
    }
    let quoted = "> export const quoted = [";
    assert!(!looks_like_clear_mdx_esm(quoted, 2..quoted.len()));
}
