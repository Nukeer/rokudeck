#!/usr/bin/env node
// Atualiza a versão do app em todos os lugares de uma vez (sem dependências):
//   npm run version:bump -- 0.2.0
// Arquivos: package.json, package-lock.json, src-tauri/Cargo.toml, src-tauri/Cargo.lock e
// src-tauri/tauri.conf.json. Edita só o campo de versão, preservando a formatação.
// Também regenera o CHANGELOG.md com o git-cliff (devDependency), já com os commits ainda
// sem tag agrupados sob vX.Y.Z, para o commit da versão levar o changelog junto.
// Depois: commit, tag vX.Y.Z e push da tag (ver "Como publicar um release" no README).
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const version = (process.argv[2] ?? "").replace(/^v/, "");

if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error("Uso: npm run version:bump -- X.Y.Z   (ex.: 0.2.0)");
  process.exit(1);
}

/** Replaces exactly `count` matches of `re` in `file` (fails loudly otherwise). */
function edit(file, re, replacement, count = 1) {
  const path = join(root, file);
  const text = readFileSync(path, "utf8");
  const found = text.match(new RegExp(re.source, re.flags.includes("g") ? re.flags : re.flags + "g"))?.length ?? 0;
  if (found !== count) {
    console.error(`${file}: esperava ${count} ocorrência(s) da versão, achei ${found}.`);
    process.exit(1);
  }
  writeFileSync(path, text.replace(re, replacement));
  console.log(`  ${file}`);
}

console.log(`Versão → ${version}`);
// package.json: o primeiro "version" do arquivo (nível raiz).
edit("package.json", /^(  "version": )"[^"]*"/m, `$1"${version}"`);
// package-lock.json: a raiz e packages[""] (os dois primeiros "version" logo após "name": "rokudeck").
edit("package-lock.json", /("name": "rokudeck",\s*"version": )"[^"]*"/g, `$1"${version}"`, 2);
// Cargo.toml: o `version` da seção [package].
edit("src-tauri/Cargo.toml", /(\[package\]\r?\nname = "rokudeck"\r?\nversion = )"[^"]*"/, `$1"${version}"`);
// Cargo.lock: o pacote rokudeck (evita diff no próximo build).
edit("src-tauri/Cargo.lock", /(name = "rokudeck"\r?\nversion = )"[^"]*"/, `$1"${version}"`);
// tauri.conf.json: "version" no nível raiz.
edit("src-tauri/tauri.conf.json", /^(  "version": )"[^"]*"/m, `$1"${version}"`);
// CHANGELOG.md: os commits desde a última tag entram como a versão nova. Comando em string
// com shell (npx é .cmd no Windows); `version` já foi validada pela regex acima.
const cliff = spawnSync(`npx --no-install git-cliff --tag v${version} -o CHANGELOG.md`, {
  cwd: root,
  stdio: ["ignore", "ignore", "pipe"],
  shell: true,
  encoding: "utf8",
});
if (cliff.status !== 0) {
  console.error(`CHANGELOG.md: falha ao rodar o git-cliff (rode \`npm ci\`).\n${cliff.stderr ?? cliff.error ?? ""}`);
  process.exit(1);
}
console.log("  CHANGELOG.md");
console.log(`Pronto. Próximo passo: git commit -am "chore: versão ${version}" && git tag v${version}`);
