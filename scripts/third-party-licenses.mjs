// Regenerates THIRD_PARTY_LICENSES.md: node scripts/third-party-licenses.mjs
// Needs cargo and an up-to-date `pnpm install`. Covers the crates linked into
// the macOS app (not build scripts or proc macros), the npm packages in the
// bundle, the font and the Rust standard library.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tauri = join(root, "src-tauri");
const TARGETS = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
const NPM = ["@fontsource/schibsted-grotesk", "@tauri-apps/api", "@tauri-apps/plugin-dialog", "svelte"];
// These ship no license file. Their upstream repositories use the text of the
// crate named here, or the MIT license with this copyright line.
const SAME_AS = {
	"@tauri-apps/plugin-dialog": "tauri-plugin-dialog",
	"alloc-stdlib": "alloc-no-stdlib",
	selectors: "cssparser",
};
const MIT_HOLDERS = [
	[/^(objc2|block2|dispatch2)/, "Copyright 2026 Mads Marquart"],
	[/^Rust standard library$/, "Copyright (c) The Rust Project Contributors"],
];
const MIT_BODY = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

const run = (cmd, args) => execFileSync(cmd, args, { cwd: tauri, encoding: "utf8", maxBuffer: 1 << 28 });

/** License and notice files of a package. Dual-licensed ones are used under MIT. */
function texts(dir, license) {
	let files = readdirSync(dir).filter(
		(f) => /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f) && !/\.(spdx|html|rs|js)$/i.test(f) && statSync(join(dir, f)).isFile(),
	);
	const mit = files.filter((f) => /mit/i.test(f));
	if (/\bMIT\b/.test(license) && !/\bAND\b/.test(license) && mit.length) {
		files = files.filter((f) => mit.includes(f) || /^(notice|copyright)/i.test(f));
	}
	return files.sort().map((f) => readFileSync(join(dir, f), "utf8").replace(/\r\n/g, "\n").trim()).filter(Boolean);
}

const packages = new Map();
const add = (p) => packages.set(`${p.name} ${p.version}`, p);

for (const target of TARGETS) {
	const meta = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target]));
	const byId = new Map(meta.packages.map((p) => [p.id, p]));
	const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
	const seen = new Set();
	const queue = [meta.resolve.root];
	while (queue.length) {
		const id = queue.pop();
		if (seen.has(id)) continue;
		seen.add(id);
		const p = byId.get(id);
		if (p.targets.some((t) => t.kind.includes("proc-macro"))) continue;
		if (id !== meta.resolve.root) {
			const license = (p.license ?? "see text").replaceAll("/", " OR ").replace(/\s+/g, " ");
			add({
				name: p.name,
				version: p.version,
				license,
				url: p.repository ?? `https://crates.io/crates/${p.name}`,
				source: `https://crates.io/api/v1/crates/${p.name}/${p.version}/download`,
						texts: texts(dirname(p.manifest_path), license),
			});
		}
		for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) queue.push(d.pkg);
	}
}

for (const name of NPM) {
	const dir = join(root, "node_modules", name);
	const p = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
	add({
		name,
		version: p.version,
		license: p.license,
		url: `https://www.npmjs.com/package/${name}`,
		texts: texts(realpathSync(dir), p.license),
	});
}

add({
	name: "Rust standard library",
	version: run("rustc", ["--version"]).split(" ")[1],
	license: "MIT OR Apache-2.0",
	url: "https://github.com/rust-lang/rust",
	texts: [],
});

const all = [...packages.values()].sort((a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version));
const groups = new Map();
for (const p of all) {
	if (!p.texts.length) {
		const twin = all.find((q) => q.name === SAME_AS[p.name]);
		const holder = MIT_HOLDERS.find(([re]) => re.test(p.name))?.[1];
		if (twin) p.texts = twin.texts;
		else if (holder && /\bMIT\b/.test(p.license)) p.texts = [`${holder}\n\n${MIT_BODY}`];
	}
	if (!p.texts.length) throw new Error(`No license text for ${p.name} ${p.version}; add it to SAME_AS or MIT_HOLDERS`);
	for (const t of p.texts) {
		const key = t.replace(/\s+/g, " ");
		if (!groups.has(key)) groups.set(key, { text: t, users: [] });
		groups.get(key).users.push(p);
	}
}
const label = (p) => `${p.name} ${p.version}`;
const mpl = all.filter((p) => /MPL/.test(p.license));
const out = [
	"# Third-party licenses",
	"",
	"Crawlspace includes the open-source software below. Generated by `scripts/third-party-licenses.mjs`; don't edit by hand.",
	"",
	"Where a package offers a choice of licenses, it is used under the one reproduced here.",
	"",
	"## Packages",
	"",
	"| Package | License |",
	"| --- | --- |",
	...all.map((p) => `| [${label(p)}](${p.url}) | ${p.license} |`),
	"",
];
if (mpl.length) {
	out.push(
		"## Source code for MPL-2.0 packages",
		"",
		"These are used unmodified. Their source is available under the Mozilla Public License 2.0 from:",
		"",
		...mpl.map((p) => `- ${label(p)}: ${p.source}`),
		"",
	);
}
out.push("## License texts", "");
for (const { text, users } of [...groups.values()].sort((a, b) => b.users.length - a.users.length)) {
	const fence = text.includes("```") ? "````" : "```";
	out.push(`### ${[...new Set(users.map(label))].join(", ")}`, "", `${fence}text`, text, fence, "");
}
writeFileSync(join(root, "THIRD_PARTY_LICENSES.md"), out.join("\n"));
console.log(`${all.length} packages, ${groups.size} texts`);
