// Generates site/src/content/docs from ../docs. docs/ stays the source of truth; nothing here edits it.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, posix, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const docs = fileURLToPath(new URL('../../docs/', import.meta.url));
const out = fileURLToPath(new URL('../src/content/docs/', import.meta.url));

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)) : e.name.endsWith('.md') ? [join(dir, e.name)] : [],
  );

// docs-relative page path -> directory-style URL path ("guide/quickstart/", "" for the index).
const urlOf = (rel) => rel.replace(/(^|\/)index\.md$/, '$1').replace(/\.md$/, '/');

rmSync(out, { recursive: true, force: true });
for (const abs of walk(docs)) {
  const rel = relative(docs, abs).split('\\').join('/');
  let body = readFileSync(abs, 'utf8').replace(/^<!-- doc_(?:type|tier): [\w-]+ -->\n/gm, '').replace(/^\n+/, '');
  const h1 = /^# (.+)\n/m.exec(body);
  const title = h1 ? h1[1].replace(/`/g, '').replace(/\s*\{#[\w-]+\}$/, '') : rel;
  if (h1) body = body.replace(h1[0], '').replace(/^\n+/, '');
  // Relative links to sibling .md pages become relative directory URLs.
  const from = posix.join('/', urlOf(rel));
  body = body.replace(/\]\(((?!https?:|mailto:|#|\/)[^)\s]+?\.md)(#[^)\s]*)?\)/g, (_, target, frag = '') => {
    const to = posix.join('/', urlOf(posix.normalize(posix.join(posix.dirname(rel), target))));
    return `](${posix.relative(from, to) || '.'}/${frag})`;
  });
  const file = join(out, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `---\ntitle: ${JSON.stringify(title)}\n---\n\n${body.trimEnd()}\n`);
}

writeFileSync(
  join(out, '404.md'),
  `---
title: Not Found
description: The page you are looking for does not exist.
---

The page does not exist. It may have moved, or the link that brought you here may have a typo.

- Start again from the [home page](/integrations/rust/).
- Use the search in the header to find the topic by name.
- Check the address for a missing or extra trailing slash.
`,
);
