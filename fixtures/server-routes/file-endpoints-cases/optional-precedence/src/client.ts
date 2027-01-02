declare const dynMethod: string;
fetch("/about");
fetch("/about", { method: dynMethod });
fetch("/x/about");
fetch("/x/about", { method: dynMethod });
fetch("/x/y");
