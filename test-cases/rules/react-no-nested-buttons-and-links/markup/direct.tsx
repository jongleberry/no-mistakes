export const excerptLink = <a href="/post"><p dangerouslySetInnerHTML={{ __html: excerpt }} /></a>;
export const action = <button {...attrs} dangerouslySetInnerHTML={{ __html: label }} />;
export const sprite = <button><svg><use href="#trash" /></svg></button>;
export const linked = <button><svg><text><a href="/more">More</a></text></svg></button>;
