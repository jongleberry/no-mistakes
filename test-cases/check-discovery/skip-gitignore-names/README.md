# skip-gitignore-names

`.gitignore` names `lib` and takes `src/lib` back with `!src/lib`. The files
under `src/lib` are tracked, so `unique-exports` must still report the duplicate
export.
