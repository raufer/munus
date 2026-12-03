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
      id: 'specification-version-6',
      // begin generated notice
      content: "This is version 6 of the specification, with version 7's changes being brought in. A rule that the reference model does not yet run is marked `[awaits the model]` where the text states it, and belongs to no conformance claim until the model runs it; §13 says what conforms.",
      // end generated notice
      isCloseable: false,
    },
    navbar: { title: 'munus', items: [] },
  },
};
