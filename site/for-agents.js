// SPDX-License-Identifier: Apache-2.0
// What the portal serves agents: each page's source, byte for byte, at the
// page's address with `.md` added; `llms.txt`, a link to each of those
// addresses; and `llms-full.txt`, every page's source whole, in the sidebar's
// order, after a line that names the page and its address. It leaves the list
// of pages in `.docusaurus/for-agents/pages.json`, where `build.mjs` checks the
// built site against it.
const fs = require('node:fs/promises');
const path = require('node:path');

/** The ids of the documents in a sidebar's items, depth first, in its order. */
function docIds(items) {
  return items.flatMap((item) => [
    ...(item.type === 'doc' ? [item.id] : []),
    ...(item.link?.type === 'doc' ? [item.link.id] : []),
    ...(item.items ? docIds(item.items) : []),
  ]);
}

module.exports = function forAgents(context) {
  const { siteDir, baseUrl, generatedFilesDir, siteConfig } = context;
  const prefix = `${siteConfig.url}${baseUrl}`;
  /** The documents' folder, `../docs`. */
  let docs = '';
  /**
   * Each page: its title; its address; its source file; its Markdown in the
   * build, `x.md` for `/x` and `x/index.md` for a folder's page at `/x/`; the
   * HTML file the generator writes for it, `x/index.html` for either; and the
   * address of its Markdown, encoded, as `llms.txt` links it.
   */
  let pages = [];
  return {
    name: 'for-agents',
    async allContentLoaded({ allContent }) {
      const version = allContent['docusaurus-plugin-content-docs'].default.loadedVersions[0];
      const byId = new Map(version.docs.map((doc) => [doc.id, doc]));
      const ids = [...new Set(Object.values(version.sidebars).flatMap(docIds))];
      docs = version.contentPath;
      pages = ids.map((id) => byId.get(id)).map((doc) => {
        const at = decodeURI(doc.permalink.slice(baseUrl.length));
        const folder = at === '' || at.endsWith('/');
        const page = {
          title: doc.title,
          address: doc.permalink,
          source: path.join(siteDir, doc.source.replace(/^@site\//, '')),
          markdown: folder ? `${at}index.md` : `${at}.md`,
          html: folder ? `${at}index.html` : `${at}/index.html`,
        };
        return { ...page, url: `${prefix}${encodeURI(page.markdown)}` };
      });
    },
    async postBuild({ outDir }) {
      const sources = await Promise.all(pages.map((page) => fs.readFile(page.source)));
      for (const [i, page] of pages.entries()) {
        await fs.mkdir(path.dirname(path.join(outDir, page.markdown)), { recursive: true });
        await fs.writeFile(path.join(outDir, page.markdown), sources[i]);
      }
      const link = (page) => `- [${page.title.replace(/[[\]]/g, '\\$&')}](${page.url})`;
      await fs.writeFile(
        path.join(outDir, 'llms.txt'),
        [`# ${siteConfig.title}`, '', '## Docs', '', ...pages.map(link), ''].join('\n'),
      );
      const full = pages.flatMap((page, i) => [
        Buffer.from(`<!-- ${page.title}: ${page.url} -->\n`),
        sources[i],
        ...(sources[i].at(-1) === 0x0a ? [] : [Buffer.from('\n')]),
      ]);
      await fs.writeFile(path.join(outDir, 'llms-full.txt'), Buffer.concat(full));
      await fs.mkdir(path.join(generatedFilesDir, 'for-agents'), { recursive: true });
      await fs.writeFile(
        path.join(generatedFilesDir, 'for-agents', 'pages.json'),
        `${JSON.stringify({ prefix, docs, pages }, null, 2)}\n`,
      );
    },
  };
};
