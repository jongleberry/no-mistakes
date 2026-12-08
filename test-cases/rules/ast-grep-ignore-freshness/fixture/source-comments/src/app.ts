// ast-grep-ignore: list-widgets
listWidgets();

// ast-grep-ignore
eval('1 + 1');

const insideString = '// ast-grep-ignore: deleted-in-string';

// ast-grep-ignore: deleted-rule
doWork();

// ast-grep-ignore: list-widgets, retired-rule -- legacy reason
listWidgets();

// ast-grep-ignore:
doMore();

/* ast-grep-ignore: deleted-block-rule */
doBlock();

// no-mistakes-disable-next-line ast-grep-ignore-freshness
// ast-grep-ignore: suppressed-deleted-rule
doSuppressed();

declare function listWidgets(): void;
declare function doWork(): void;
declare function doMore(): void;
declare function doBlock(): void;
declare function doSuppressed(): void;
