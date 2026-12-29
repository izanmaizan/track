import { getStroke } from 'perfect-freehand';

export type Point = [number, number, number?];

export const svg = <K extends keyof SVGElementTagNameMap>(name: K) =>
  document.createElementNS('http://www.w3.org/2000/svg', name);

export function penPath(points: Point[], size: number, pressure = false): string {
  const outline = getStroke(points, { size, thinning: 0.55, smoothing: 0.6, streamline: 0.45, simulatePressure: !pressure });
  if (outline.length < 3) return '';
  const middle = (a: number[], b: number[]) => `${((a[0] + b[0]) / 2).toFixed(2)} ${((a[1] + b[1]) / 2).toFixed(2)}`;
  const curve = outline.map((point, i) => {
    const next = outline[(i + 1) % outline.length];
    return `${point[0].toFixed(2)} ${point[1].toFixed(2)} ${middle(point, next)}`;
  });
  return `M${middle(outline[outline.length - 1], outline[0])}Q${curve.join(' ')}Z`;
}

export function loop(x: number, y: number, rx: number, ry: number, steps = 64): Point[] {
  const from = -2.1;
  const turn = Math.PI * 2 + 0.45;
  return Array.from({ length: steps + 1 }, (_, i) => {
    const t = i / steps;
    const angle = from + turn * t;
    const drift = 1.05 - 0.09 * t;
    return [x + Math.cos(angle) * rx * drift, y + Math.sin(angle) * ry * drift];
  });
}

export function play(points: Point[], duration: number, frame: (part: Point[]) => void): () => void {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    frame(points);
    return () => {};
  }
  let id = 0;
  let start = 0;
  const step = (now: number) => {
    start ||= now;
    const t = Math.min((now - start) / duration, 1);
    const eased = t < 0.5 ? 2 * t * t : 1 - (2 - 2 * t) ** 2 / 2;
    frame(points.slice(0, Math.max(2, Math.ceil(eased * points.length))));
    if (t < 1) id = requestAnimationFrame(step);
  };
  id = requestAnimationFrame(step);
  return () => cancelAnimationFrame(id);
}
