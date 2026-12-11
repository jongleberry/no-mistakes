# Unrelated parse failure workload

The saved entrypoint makes one direct per-item storage call and passes the
same sink to a per-item callback. The workload module adds ordinary resolved
calls. The malformed module is outside the rule's include scope and has no
importers. Both findings are present with or without that module.

From this directory, expand the saved workload to the scale used in #6484.

```sh
scratch=$(mktemp -d)
cp -R . "$scratch"
for index in $(seq -f '%04g' 0 479); do
  cp src/workload.mts "$scratch/src/work-$index.mts"
done
rm "$scratch/src/workload.mts"
```

Run `no-mistakes check --root . --format json --timeout 0` from the scratch
directory using each release binary. Run a second set of samples with
`--timings` to read the rule's phase duration. Run both configurations again
after removing `unrelated.mts` from the scratch directory for the control.
