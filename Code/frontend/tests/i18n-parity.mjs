import fs from 'node:fs';
import path from 'node:path';

const LOCALES_DIR = path.resolve('src/locales');
const SRC_DIR = path.resolve('src');

function flattenKeys(obj, prefix = '') {
  const keys = [];
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === 'object' && !Array.isArray(v)) {
      keys.push(...flattenKeys(v, full));
    } else {
      keys.push(full);
    }
  }
  return keys.sort();
}

const enDir = path.join(LOCALES_DIR, 'en');
const zhDir = path.join(LOCALES_DIR, 'zh-HK');

const enFiles = fs.readdirSync(enDir).filter((f) => f.endsWith('.json')).sort();
const zhFiles = fs.readdirSync(zhDir).filter((f) => f.endsWith('.json')).sort();

if (JSON.stringify(enFiles) !== JSON.stringify(zhFiles)) {
  console.error('Locale file mismatch:', { enFiles, zhFiles });
  process.exit(1);
}

let totalKeys = 0;
const keysByNs = new Map();
for (const file of enFiles) {
  const ns = file.replace(/\.json$/, '');
  const enJson = JSON.parse(fs.readFileSync(path.join(enDir, file), 'utf8'));
  const zhJson = JSON.parse(fs.readFileSync(path.join(zhDir, file), 'utf8'));
  const enKeys = flattenKeys(enJson);
  const zhKeys = flattenKeys(zhJson);

  const missingInZh = enKeys.filter((k) => !zhKeys.includes(k));
  const missingInEn = zhKeys.filter((k) => !enKeys.includes(k));

  if (missingInZh.length > 0 || missingInEn.length > 0) {
    console.error(`Key parity failure in ${file}:`, { missingInZh, missingInEn });
    process.exit(1);
  }
  keysByNs.set(ns, new Set(enKeys));
  totalKeys += enKeys.length;
}

// Scan TSX files for forbidden inline culture checks and missing static t('...') keys
function walkTsx(dir) {
  const results = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...walkTsx(full));
    } else if (entry.name.endsWith('.tsx')) {
      results.push(full);
    }
  }
  return results;
}

const tsxFiles = walkTsx(SRC_DIR);
const forbiddenPattern = /(lang\s*===|i18n\.language\s*===|language\s*===)/;
const missingRefs = [];
for (const file of tsxFiles) {
  const content = fs.readFileSync(file, 'utf8');
  if (forbiddenPattern.test(content)) {
    console.error(`Forbidden inline culture check found in ${file}`);
    process.exit(1);
  }
  const nsMatch = content.match(/useTranslation\(\s*(?:\[\s*['"]([a-zA-Z0-9_-]+)['"]|['"]([a-zA-Z0-9_-]+)['"])/);
  const defaultNs = nsMatch ? (nsMatch[1] || nsMatch[2]) : null;
  if (!defaultNs) continue;

  const tCallRe = /\bt\(\s*['"]([^'"`$]+)['"]\s*(?:,|\))/g;
  let m;
  while ((m = tCallRe.exec(content)) !== null) {
    const rawKey = m[1];
    let ns = defaultNs;
    let key = rawKey;
    if (rawKey.includes(':')) {
      const idx = rawKey.indexOf(':');
      ns = rawKey.slice(0, idx);
      key = rawKey.slice(idx + 1);
    }
    const nsKeys = keysByNs.get(ns);
    if (!nsKeys || !nsKeys.has(key)) {
      missingRefs.push(`${path.relative(SRC_DIR, file)}: t('${rawKey}')`);
    }
  }
}

if (missingRefs.length > 0) {
  console.error('Missing translation keys referenced in TSX:', missingRefs);
  process.exit(1);
}

console.log(
  `i18n parity check PASSED: ${enFiles.length} namespaces, ${totalKeys} keys matched across en & zh-HK, ${tsxFiles.length} TSX files clean.`
);
