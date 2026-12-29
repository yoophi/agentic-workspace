// Drawn here so the package adds no icon dependency to its consumers. Shapes follow Lucide (ISC).
const shapes = {
  send: "m5 12 7-7 7 7M12 19V5",
  at: "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8",
  down: "m6 9 6 6 6-6",
  up: "m18 15-6-6-6 6",
  check: "M20 6 9 17l-5-5",
  close: "M18 6 6 18M6 6l12 12",
};

export const Icon = ({ name, size }: { name: keyof typeof shapes; size: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={shapes[name]} /></svg>
);
