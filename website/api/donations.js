import { list, put } from '@vercel/blob';
import { fileFor, forDisplay, isFromSaweria, isTest, isValid } from '../src/donations.js';

const shown = 6;

export async function GET() {
  if (!process.env.BLOB_READ_WRITE_TOKEN || !process.env.SAWERIA_STREAM_KEY) {
    return new Response('Not set up', { status: 503 });
  }
  const { blobs } = await list({ prefix: 'donations/', limit: shown });
  const donations = await Promise.all(blobs.map(async ({ url }) => (await fetch(url)).json()));
  return Response.json(donations, { headers: { 'Cache-Control': 'public, s-maxage=60, stale-while-revalidate=600' } });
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
    await put(fileFor(donation), JSON.stringify(forDisplay(donation)), {
      access: 'public',
      addRandomSuffix: false,
      allowOverwrite: true,
      contentType: 'application/json',
    });
  }
  return new Response('Thank you');
}
