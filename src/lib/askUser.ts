/** Choice labels that mean "let me type" — do not submit the label as the answer. */
export function isFreeTextIntentChoice(choice: string): boolean {
  const c = choice.trim().toLowerCase();
  return (
    /type my own|i will type|i'll type|i'll write|write my own|custom answer|digitar|escrever|minha própria|minha propria/.test(
      c,
    ) ||
    /^other\b/.test(c) ||
    c === "other"
  );
}
