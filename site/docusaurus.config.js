// SPDX-License-Identifier: Apache-2.0
// The portal's configuration. It reads the documents in place, from ../docs,
// and holds none of its own. The settings are the ones the portal experiment
// fixed; `for-agents.js` writes what the portal serves agents.

/** Where the site is served: set by whoever deploys it; locally, `docusaurus serve`'s address. */
const url = process.env.SITE_URL ?? 'http://localhost:3000';
const baseUrl = process.env.SITE_BASE ?? '/';

module.exports = {
  title: 'munus',
  url,
  baseUrl,
  onBrokenLinks: 'throw',
  onBrokenAnchors: 'throw',
  onDuplicateRoutes: 'throw',
  markdown: {
    // A `.md` file is CommonMark, so `<=`, `{…}` and `Map<K, V>` render as written.
    format: 'detect',
    mermaid: true,
    hooks: { onBrokenMarkdownLinks: 'throw', onBrokenMarkdownImages: 'throw' },
  },
  // The faster bundler (Rspack, SWC) refuses to load without the v4 flags.
  future: { v4: true, faster: true },
  themes: [
    '@docusaurus/theme-mermaid',
    [
      '@easyops-cn/docusaurus-search-local',
      { hashed: true, indexBlog: false, docsDir: '../docs', docsRouteBasePath: '/' },
    ],
  ],
  presets: [
    [
      'classic',
      {
        docs: {
          path: '../docs',
          routeBasePath: '/',
          sidebarPath: './sidebars.js',
          // A hub guides an agent in the repository; it is not a page.
          exclude: ['**/AGENTS.md'],
        },
        blog: false,
        pages: false,
      },
    ],
  ],
  plugins: ['./for-agents.js'],
  themeConfig: {
    // Every page says that the specification is under revision, in the words
    // of `docs/spec/index.md`, which `cargo xtask gen` copies here.
    announcementBar: {
      id: 'version-5-under-revision',
      // begin generated notice
      content: "This is version 5 of the specification, and it is under revision. A rebuild of the kernel from this text alone found two errors, both in its wording on budgets, and 36 places that can be read in two ways; and the reference model beside it differs from the text in places. The next version is being prepared: it says which rules the reference model runs, and it defines conformance by that model and a kit of its scenarios.",
      // end generated notice
      isCloseable: false,
    },
    navbar: { title: 'munus', items: [] },
  },
};
