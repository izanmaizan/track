import { get, list, put } from '@vercel/blob';
import { fileFor, forDisplay, isFromSaweria, isTest, isValid } from '../src/donations.js';

const shown = 6;
const latest = 'latest.json';

const read = async (path) => {
  const file = await get(path, { access: 'public', useCache: false });
  return file?.stream ? new Response(file.stream).json() : null;
};

const write = (path, value) =>
  put(path, JSON.stringify(value), {
    access: 'public',
    addRandomSuffix: false,
    allowOverwrite: true,
    contentType: 'application/json',
  });

async function refresh() {
  const { blobs } = await list({ prefix: 'donations/', limit: shown });
  const donations = (await Promise.all(blobs.map(({ pathname }) => read(pathname)))).filter(Boolean);
  await write(latest, donations);
  return donations;
}

export async function GET() {
  if (!process.env.BLOB_STORE_ID || !process.env.SAWERIA_STREAM_KEY) return new Response('Not set up', { status: 503 });
  const donations = (await read(latest)) ?? (await refresh());
  return Response.json(donations, { headers: { 'Cache-Control': 'public, s-maxage=300, stale-while-revalidate=3600' } });
}

export async function POST(request) {
  const key = process.env.SAWERIA_STREAM_KEY;
  if (!key) return new Response('Not set up', { status: 503 });
  const donation = await request.json().catch(() => null);
  if (!donation || !isFromSaweria(donation, request.headers.get('Saweria-Callback-Signature'), key)) {
    return new Response('Not from Saweria', { status: 403 });
  }
  if (!isValid(donation)) return new Response('Not a donation', { status: 400 });
  if (!isTest(donation)) {
    await write(fileFor(donation), forDisplay(donation));
    await refresh();
  }
  return new Response('Thank you');
}
