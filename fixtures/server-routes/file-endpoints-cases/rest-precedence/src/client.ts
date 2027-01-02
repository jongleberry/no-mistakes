declare const dynMethod: string;
fetch("/x/raw");
fetch("/x/raw", { method: dynMethod });
fetch("/docs");
fetch("/docs", { method: dynMethod });
fetch("/docs/guide");
fetch("/docs/guide", { method: dynMethod });
fetch("/other/path");
fetch("/x/raw?fmt=txt", { method: dynMethod });
