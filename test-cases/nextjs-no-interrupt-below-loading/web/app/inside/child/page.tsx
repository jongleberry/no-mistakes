import {requireSession} from 'external-auth';
export default function Page() { requireSession(); }
