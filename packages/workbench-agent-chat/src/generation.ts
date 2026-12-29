import { useState } from "react";

/** Counts the documents a window has shown: the `generation` that makes `useAgent` start over when `key` changes. */
export function useGeneration(key: string | null): number {
  const [seen, setSeen] = useState({ key, generation: 0 });
  if (seen.key !== key) setSeen({ key, generation: seen.generation + 1 });
  return seen.key === key ? seen.generation : seen.generation + 1;
}
