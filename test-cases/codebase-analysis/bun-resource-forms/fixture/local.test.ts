import page from "./page.html";
function serve(options: unknown) {}
function file(name: string) {}
serve({ routes: { "/": page } });
file("data.txt");
