import { card } from '../src/stats.js';

export async function GET() {
  const token = process.env.GITHUB_TRAFFIC_TOKEN;
  if (!token) return new Response('Not set up', { status: 503 });
  const read = async (kind) => {
    const response = await fetch(`https://api.github.com/repos/izanmaizan/track/traffic/${kind}`, {
      headers: { Authorization: `Bearer ${token}`, Accept: 'application/vnd.github+json', 'User-Agent': 'openstrack' },
    });
    if (!response.ok) throw new Error(`GitHub traffic ${kind}: ${response.status}`);
    return response.json();
  };
  try {
    const [views, clones] = await Promise.all([read('views'), read('clones')]);
    return new Response(card(views, clones), {
      headers: { 'Content-Type': 'image/svg+xml', 'Cache-Control': 'public, max-age=300, s-maxage=300' },
    });
  } catch (error) {
    console.error(error.message);
    return new Response('GitHub did not answer', { status: 502 });
  }
}
