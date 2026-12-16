import { defineRouteMiddleware } from '@astrojs/starlight/route-data';

// shortcut: fixed here until @ocx-sh/theme ships it upstream (follow-up E5), remove when the theme version is raised.
// Starlight labels the first "On this page" entry "Overview" on every page; it links to the page itself,
// so it takes the page title (the sidebar's name for that target) and one target keeps one link text (UX-A11Y-33).
export const onRequest = defineRouteMiddleware((context) => {
  const route = context.locals.starlightRoute;
  const first = route.toc?.items[0];
  if (first?.slug === '_top') first.text = route.entry.data.title;
});
