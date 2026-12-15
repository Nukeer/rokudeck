// Gera o latest.json do updater a partir de um instalador já assinado.
//
// Usado só pelo caminho de assinatura via SignPath no release.yml: lá o instalador é
// assinado fora do `tauri build`, então a assinatura minisign (.sig) e o latest.json
// precisam ser refeitos depois. O formato imita o que o tauri-action publica hoje
// (chaves `windows-x86_64` e `windows-x86_64-nsis`).
//
// Uso: node scripts/updater-json.mjs <versão> <arquivo.sig> <url do instalador> <notas.md> <saída.json>
import { readFileSync, writeFileSync } from 'node:fs';

const [version, sigPath, url, notesPath, outPath] = process.argv.slice(2);
if (!version || !sigPath || !url || !notesPath || !outPath) {
  console.error('uso: node scripts/updater-json.mjs <versão> <arquivo.sig> <url> <notas.md> <saída.json>');
  process.exit(1);
}

const signature = readFileSync(sigPath, 'utf8').trim();
const notes = readFileSync(notesPath, 'utf8').trim();
const platform = { signature, url };

const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': platform,
    'windows-x86_64-nsis': platform,
  },
};

writeFileSync(outPath, JSON.stringify(manifest, null, 2) + '\n');
console.log(`latest.json gerado para v${version} em ${outPath}`);
