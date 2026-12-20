import {forbidden} from 'next/navigation';
function deny() { forbidden(); }
export default function Page() { deny(); }
