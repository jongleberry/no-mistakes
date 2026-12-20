import {safe} from '../../../auth';
function redirect() { return safe(); }
export default function Page() { return redirect(); }
import {notFound} from 'next/navigation';
function unused() { notFound(); }
export async function update() {
  'use server';
  notFound();
}
