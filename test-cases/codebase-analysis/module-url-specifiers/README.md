# `new URL("file", import.meta.url)` without `./`

By the URL standard the path is relative to the module. A bundler resolves it as a module
when no such file is there. Each file in `fixture/src` starts one worker or names one image,
and its name says which form it uses. `legacy` has a `baseUrl` and no `paths`.
`catch-all` has a `paths` entry that matches every name and has no file for the package.

`src/encoder` is a folder with the name of the exact alias `encoder`, and does not hide it.
`src/workers/deleted.worker.ts` does not exist: `deleted-worker.diff` deletes it.
`blend.worker` and `grain.worker` exist as a `.ts` source and as the `.js` file built from it.
