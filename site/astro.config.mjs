// The Rust SDK section of ocx.sh, mounted at /integrations/rust/ (a claim in the theme's nav.json).
import starlight from '@astrojs/starlight';
import ocxTheme from '@ocx-sh/theme/starlight';
import { defineConfig } from 'astro/config';

export default defineConfig({
  base: '/integrations/rust/',
  // Starlight reads it before plugins run, so the theme checks it rather than sets it.
  trailingSlash: 'always',
  devToolbar: { enabled: false },
  integrations: [
    starlight({
      title: 'ocx-sdk',
      customCss: ['./src/styles/site.css'],
      description: 'Rust SDK for OCX.',
      // shortcut: fixed here until @ocx-sh/theme ships it upstream (follow-up E5), remove when the theme version is raised: the theme header already links "GitHub" to the org, so this link needs its own name.
      social: [{ icon: 'github', label: 'ocx-sdk-rust on GitHub', href: 'https://github.com/ocx-sh/ocx-sdk-rust' }],
      editLink: { baseUrl: 'https://github.com/ocx-sh/ocx-sdk-rust/edit/main/docs/' },
      // The docs use ```rust-run and ```rust-no-run fences (doctests run them); Shiki has no such grammar.
      expressiveCode: { shiki: { langAlias: { 'rust-run': 'rust', 'rust-no-run': 'rust' } } },
      routeMiddleware: './src/route-middleware.ts',
      plugins: [ocxTheme()],
      sidebar: [
        // shortcut: fixed here until @ocx-sh/theme ships it upstream (follow-up E5), remove when the theme version is raised: the label is the page title, the one name for this target.
        { label: 'ocx-sdk for Rust', link: '/' },
        { label: 'Start', items: ['guide/quickstart', 'guide/bootstrap'] },
        {
          label: 'Guides',
          items: [
            'guide/run-a-tool',
            'guide/arguments',
            'guide/projects',
            'guide/publish',
            'guide/session-config',
            'guide/errors-and-retry',
            'guide/reproducible-ci',
            'guide/upgrade',
            {
              label: 'Troubleshooting',
              items: [
                'guide/troubleshooting',
                'guide/troubleshooting/find-ocx',
                'guide/troubleshooting/binary-contract',
                'guide/troubleshooting/failed-call',
                'guide/troubleshooting/stopped-call',
                'guide/troubleshooting/download-network',
                'guide/troubleshooting/download-url',
                'guide/troubleshooting/download-release',
                'guide/troubleshooting/download-install',
                'guide/troubleshooting/download-store',
              ],
            },
          ],
        },
        { label: 'Concepts', items: ['concepts/layers'] },
        { label: 'Reference', items: ['reference/api'] },
      ],
    }),
  ],
});
