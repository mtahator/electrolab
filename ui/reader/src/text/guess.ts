// The language of a code block without one in its fence (design-language §17.18): a few telling
// signs per language, the strongest wins; nothing when none is clear.

const SIGNS: [lang: string, signs: RegExp[]][] = [
  ["python", [/^\s*def \w+\(.*\):\s*$/m, /^\s*(?:from \S+ )?import \w+(?: as \w+)?\s*$/m, /^\s*(?:if|for|while|with|class)\b.*:\s*$/m, /\bprint\(/, /\bself\./]],
  ["rust", [/\bfn \w+\s*[<(]/, /\blet (?:mut )?\w+\s*:/, /\bimpl\b|\bpub fn\b|::new\(/, /->\s*\w+\s*\{/, /\b(?:u32|i64|usize|Vec<|Option<)/]],
  ["c++", [/^#include\s*[<"]/m, /\bint main\s*\(/, /\bstd::/, /\bprintf\(|\bcout\b/]],
  ["java", [/\bpublic (?:static )?(?:class|void)\b/, /\bSystem\.out\.print/, /\bString\[\] args\b/]],
  ["typescript", [/:\s*(?:string|number|boolean)\b[;,)=]/, /\binterface \w+\s*\{/, /\bexport type\b/]],
  ["javascript", [/\b(?:const|let|var) \w+\s*=/, /\bconsole\.log\(/, /=>\s*[{(\w]/, /\bfunction\s*\w*\(/]],
  ["json", [/^\s*[{[][\s\S]*[}\]]\s*$/, /"[^"]+"\s*:/]],
  ["sql", [/\bSELECT\b[\s\S]*\bFROM\b/i, /\b(?:INSERT INTO|CREATE TABLE|UPDATE \w+ SET)\b/i]],
  ["shell", [/^\s*(?:\$ )?(?:pip|npm|pnpm|cargo|git|cd|ls|sudo|apt|brew|make|python3?) /m, /&&|\|\s*grep\b/]],
  ["latex", [/\\begin\{\w+\}/, /\\(?:frac|section|usepackage|documentclass)\b/]],
  ["html", [/<\/?(?:div|span|html|body|p|a)\b[^>]*>/i]],
  ["css", [/^[.#]?[\w-]+\s*\{[^}]*:[^}]*;?\s*\}/m]],
];

export function guessLanguage(code: string): string {
  let best = "";
  let most = 0;
  for (const [lang, signs] of SIGNS) {
    const n = signs.filter((s) => s.test(code)).length;
    // JSON only when it parses; a single sign is enough for the clearest languages.
    if (lang === "json") {
      try {
        JSON.parse(code);
        if (n > 0) return "json";
      } catch {
        continue;
      }
    }
    if (n > most) {
      most = n;
      best = lang;
    }
  }
  return best;
}
