impl SymbolIndex {
    fn from_source_buckets_and_globs(
        source_buckets: SourceBuckets,
        unresolved_glob_loaders: Vec<Arc<Path>>,
    ) -> Self {
        let mut sources = crate::fx::fx_map_with_capacity(source_buckets.len());

        for (source, entries) in source_buckets {
            let mut importers = Vec::with_capacity(entries.len());
            // Many importer rows can share a symbol; grow by distinct keys
            // instead of reserving a hash bucket for every import occurrence.
            let mut by_symbol = fx_map();
            let mut readers = Vec::new();
            let mut barrel_exports = fx_set();
            for entry in entries {
                let (imported_name, importer) = match entry {
                    SourceBucketEntry::File(path) => {
                        importers.push(path);
                        continue;
                    }
                    SourceBucketEntry::Reader(reader) => {
                        readers.push(reader);
                        continue;
                    }
                    SourceBucketEntry::BarrelExport(name) => {
                        barrel_exports.insert(name);
                        continue;
                    }
                    SourceBucketEntry::Symbol(name, record) => (name, record),
                };
                importers.push(importer.0.clone());
                by_symbol
                    .entry(imported_name)
                    .or_insert_with(Vec::new)
                    .push(importer);
            }
            importers.sort_by(|left, right| left.as_os_str().cmp(right.as_os_str()));
            importers.dedup();
            sources.insert(
                source,
                SourceIndex {
                    by_symbol,
                    file_importers: importers,
                    readers,
                    barrel_exports,
                },
            );
        }

        let mut unresolved_glob_loaders = unresolved_glob_loaders;
        unresolved_glob_loaders.sort_by(|left, right| left.as_os_str().cmp(right.as_os_str()));
        unresolved_glob_loaders.dedup();
        Self {
            sources,
            unresolved_glob_loaders,
        }
    }

}
