# Accessibility gate

`task docs:a11y` serves `site/dist` and runs ux-quality gate steps 2 to 4; `task docs:a11y -- --red-demo` runs step 5.
On a machine with the browser's system libraries it runs as is; without them, export `LD_LIBRARY_PATH` (and `PW_CHROMIUM`) before `task docs:a11y`.
Tools are pinned in `package.json` (own npm project, lock committed); bump them together with `a11y-baseline.json`.

## Baseline reasons (`a11y-baseline.json`, needs-review only)

- `color-contrast` 438: axe reports `bgOverlap` on the "On this page" panel, the page-open search dialog and the theme header, and it counts each outline link as one item, so the number grows with the headings of the pages. Every item was read on 2026-12-15: 278 on the pages (18 pages, 2 schemes) and 58 in the search-dialog state, each with its computed colour over its composited background. The lowest ratio is 4.65:1 (the current sidebar entry on its tinted row in the search dialog, light scheme), against 4.5:1. The recurring outline items measure 5.17 and 5.18 (light) and 6.32 and 6.38 (dark); the remaining page items are body text at 15.11 (light) and 15.81 (dark). The 26 items above the earlier 310 sit on the two pages added for download failures (12 each) and 2 more on earlier pages; all are at or above 5.17:1. The 4 items above 336 are the outline links of the two sections added on 2026-12-17 (`#remove` on the session page, `#stderr` on the errors page), one per scheme; they are recurring outline items and were not measured again. The 98 items above 340 came with the five guides, the landing page groups and the sidebar entries added on 2026-12-23. All 438 were measured again that day (23 pages, 370 items on the pages and 68 in the search-dialog state): the lowest is still 4.65:1, the next is 4.94:1, and every other item is at or above 5.17:1. Re-read the items when the count rises.
- `aria-hidden-focus` 12: the search dialog state, where the page behind the open modal is inert by design.

The fixture waits for finite CSS transitions and animations to end before it scans (`settle` in `axe-fixture.mjs`). The theme fades header colours when it applies the scheme after load, and a scan inside that fade reported two header contrast failures that were gone 150 ms later, seen under CPU load. `settle` reads `document.getAnimations()` again after each wait, two frames later, so an animation that starts meanwhile is awaited too; the whole wait is capped at 5 s. Infinite animations are not awaited.

A page that does not settle within the cap fails the scan: the run prints `NOT SETTLED <scheme> <page> did not settle within 5000 ms; still running: <property> on <element>` and exits 1, and that page is not scanned. A page that never settles is a finding, not a page to scan anyway.

Once settled, the two header elements measure as computed from the theme tokens (`@ocx-sh/theme` `tokens.css`) with the WCAG 2.x formula: `--ocx-color-fg-subtle` on `--ocx-color-surface` is 5.55:1 in the light scheme (`#5f6979` on `#ffffff`) and 5.89:1 in the dark scheme (`#8b97a8` on `#151a22`), both above 4.5:1. A contrast failure reported on a settled page is therefore real.

Each fix to a theme defect carries a `shortcut:` comment (follow-up E5); remove it when the theme version is raised.
