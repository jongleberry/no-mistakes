# `new URL("file", import.meta.url)` without `./`

By the URL standard the path is relative to the module. A bundler resolves it as a module
when no such file is there. Each file in `fixture/src` starts one worker or names one image,
and its name says which form it uses. `legacy` has a `baseUrl` and no `paths`.
