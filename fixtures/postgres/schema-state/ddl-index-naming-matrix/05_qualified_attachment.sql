SELECT pg_catalog.set_config('search_path', 'path_scope' || ',public', false);
ALTER INDEX path_scope.scoped_parent_idx ATTACH PARTITION path_scope.scoped_child_idx;
