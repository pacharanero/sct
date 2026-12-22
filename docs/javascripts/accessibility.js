// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

// Zensical keeps the header and drawer switch across instant navigations.
const progress = document.querySelector(".md-progress");
if (progress) document.querySelector(".md-header")?.append(progress);

// Move keyboard focus into the open drawer, then close it when Tab leaves.
// Otherwise focus can disappear behind the overlay.
const drawer = document.querySelector("#__drawer");
drawer?.addEventListener("change", () => {
  // Wait for the theme to remove `inert`. The current page may be in a
  // collapsed section, and the 404 page has no active link.
  requestAnimationFrame(() => {
    if (!drawer.checked) return;
    const nav = document.querySelector("#__nav");
    if (!nav) return;
    nav.querySelector("a.md-nav__link--active")?.focus();
    if (!nav.contains(document.activeElement)) nav.querySelector("a.md-nav__link")?.focus();
  });
});
document.addEventListener("focusin", event => {
  if (drawer?.checked && !event.target.closest("#__nav, [data-md-component='drawer']")) {
    drawer.click();
  }
});

// Zensical only gives overflowing code a tab stop on non-touch devices.
// A tablet can have a keyboard too. Recheck when tabs, fonts or widths change.
const scrollRegions = new ResizeObserver(entries => {
  for (const { target } of entries) {
    if (target.scrollWidth > target.clientWidth) {
      target.tabIndex = 0;
      // The diagram starts with the RF2 release at the top centre.
      if (target.matches(".data-map")) {
        target.scrollLeft = (target.scrollWidth - target.clientWidth) / 2;
      }
    } else {
      target.removeAttribute("tabindex");
    }
  }
});

// Instant navigation replaces the article and sidebars on each visit.
document$.subscribe(() => {
  scrollRegions.disconnect();
  for (const region of document.querySelectorAll("article pre > code, .md-typeset__scrollwrap, .data-map")) {
    scrollRegions.observe(region);
  }

  // Only stack the three-column option lists. Comparison tables need their grid.
  for (const table of document.querySelectorAll("article table")) {
    const headings = table.tHead?.rows[0]?.cells;
    if (
      headings?.length === 3 &&
      headings[1].textContent.trim() === "Default" &&
      headings[2].textContent.trim() === "Description"
    ) {
      table.setAttribute("data-options", "");
    }
  }

  // The theme marks each copy toolbar as a separate navigation landmark.
  for (const toolbar of document.querySelectorAll(".md-code__nav")) {
    toolbar.setAttribute("role", "presentation");
  }
  document.querySelector(".md-path")?.setAttribute("aria-label", "Breadcrumbs");

  // A label alone doesn't expose the open/closed state to screen readers.
  // Focus the native switch instead, retaining Enter as well as Space.
  for (const label of document.querySelectorAll(".md-nav__link[for][tabindex]")) {
    const control = label.control;
    if (!control || !label.id) continue;
    label.removeAttribute("tabindex");
    control.setAttribute("aria-labelledby", label.id);
    control.addEventListener("keydown", event => {
      if (event.key === "Enter") control.click();
      // Zensical ignores keyboard shortcuts while an input has focus.
      if (event.key === "Escape" && drawer?.checked) drawer.click();
    });
  }

  const contents = document.querySelector(".md-sidebar--secondary");
  const toggle = contents?.querySelector("#__toc");
  if (!toggle) return;

  toggle.setAttribute("aria-label", "On this page");
  contents.addEventListener("click", event => {
    if (event.target.closest("a")) toggle.checked = false;
  });
  contents.addEventListener("focusout", event => {
    if (event.relatedTarget && !contents.contains(event.relatedTarget)) toggle.checked = false;
  });
  contents.addEventListener("keydown", event => {
    if (event.key === "Escape" && toggle.checked) {
      toggle.checked = false;
      toggle.focus();
    }
  });
});
