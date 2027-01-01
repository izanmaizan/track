const tile = (x, label, { count, uniques }) => `
  <g transform="translate(${x} 0)">
    <text x="36" y="58" font-size="22" fill="#625f5b">${label}</text>
    <text x="36" y="150" font-size="88" font-weight="800" fill="#d9502f">${Number(count).toLocaleString('en-US')}</text>
    <text x="36" y="192" font-size="22" fill="#151413">${Number(uniques).toLocaleString('en-US')} unique</text>
  </g>`;

export const card = (views, clones) => `<svg xmlns="http://www.w3.org/2000/svg" width="800" height="256" viewBox="0 0 800 256" font-family="-apple-system, Segoe UI, Helvetica, Arial, sans-serif" role="img" aria-label="Last 14 days: ${Number(views.count)} views, ${Number(clones.count)} clones">
  <rect x="1" y="1" width="798" height="254" rx="16" fill="#fcfcfb" stroke="#e3e1de" stroke-width="2"/>${tile(0, 'Views', views)}${tile(400, 'Clones', clones)}
  <path d="M400 36V192M36 212H764" stroke="#e3e1de" stroke-width="2"/>
  <text x="400" y="240" font-size="16" text-anchor="middle" fill="#625f5b">GitHub traffic, last 14 days</text>
</svg>`;
