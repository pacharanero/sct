// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// From the repository root, serve the unmodified application asset:
// python3 -m http.server 18421 --bind 127.0.0.1 --directory assets
// Run Playwright MCP browser_run_code_unsafe with filename set to the absolute
// path of this file. No npm packages, running SCT server, or licensed data needed.
// Only the initial asset fetch reaches a server. All test-page requests, including
// CDN scripts/styles, are intercepted. Stop the asset server when finished.

async (page) => {
  const asset = await page.request.get("http://127.0.0.1:18421/index.html");
  if (!asset.ok()) throw new Error(`GUI asset fetch failed: ${asset.status()}`);
  const html = await asset.text();
  if (!html.includes("function renderConcept(")) {
    throw new Error("Asset server must serve this checkout's assets/index.html");
  }

  const context = await page.context().browser().newContext();
  const origin = "http://127.0.0.1:18422";
  const payload = "');window.__guiBoundaryExecuted=true;//\"<svg onload=window.__guiBoundaryExecuted=true>\\&?#";
  const display = "<img src=x onerror=window.__guiBoundaryExecuted=true>";
  const literal = `"two  spaces: ${display}"^^xsd:string`;
  const passed = [];
  let ids;
  let requests;
  let unexpected;
  let pageErrors;
  let delayFocal;

  const apiUrl = (kind, id) => `${origin}/api/${kind}/${encodeURIComponent(id)}`;
  const assert = (condition, message) => {
    if (!condition) throw new Error(message);
  };

  try {
    await context.addInitScript(() => { window.__guiBoundaryExecuted = false; });
    await context.route("**/*", async route => {
      const request = route.request();
      const url = request.url();
      if (!url.startsWith(`${origin}/`)) {
        // The detail view needs neither CDN styling nor D3. Never contact a CDN.
        if (["script", "stylesheet"].includes(request.resourceType())) {
          return route.fulfill({
            status: 200,
            contentType: request.resourceType() === "script" ? "text/javascript" : "text/css",
            body: "",
          });
        }
        unexpected.push(request.url());
        return route.abort();
      }
      const pathname = url.slice(origin.length).split("?")[0];
      if (pathname === "/") {
        return route.fulfill({ status: 200, contentType: "text/html", body: html });
      }
      requests.push(request.url());
      let body;
      if (pathname === "/api/hierarchy") {
        body = { hierarchies: [] };
      } else if (pathname === "/api/search") {
        body = { total: 1, results: [{ id: ids.focal, preferred_term: "Focal result" }] };
      } else if (request.url() === apiUrl("concept", ids.focal)) {
        if (delayFocal) await delayFocal;
        body = {
          id: ids.focal,
          preferred_term: "Focal concept",
          fsn: display,
          synonyms: [display],
          parents: [{ id: ids.parent, fsn: "Parent target" }],
          attributes: { site: [{ id: ids.attribute, fsn: "Attribute target" }] },
          children_count: 1,
          owl: {
            status: "available",
            terms: { [ids.focal]: "Focal concept", [ids.owl]: display, "55641003": "unsafe |term|" },
            axioms: [
              {
                id: "first",
                owl_expression: display,
                axiom: {
                  operator: "SubClassOf",
                  arguments: [
                    { operator: "ObjectIntersectionOf", arguments: [
                      { id: "55641003" },
                      { operator: "DataHasValue", arguments: [{ id: ids.owl }, { literal }] },
                    ] },
                    { id: ids.focal },
                  ],
                },
              },
              { id: payload, owl_expression: `Unknown(\n${display})`, parse_error: display },
            ],
          },
        };
      } else if ([ids.parent, ids.attribute, ids.child, ids.owl].some(id => request.url() === apiUrl("concept", id))) {
        const id = decodeURIComponent(pathname.slice("/api/concept/".length));
        body = {
          id,
          preferred_term: "Reached target",
          children_count: 0,
          owl: id === ids.parent ? { status: "unavailable" }
            : id === ids.attribute ? { status: "read_error" }
            : { status: "available", terms: {}, axioms: [] },
        };
      } else if (request.url() === apiUrl("children", ids.focal)) {
        body = { children: [{ id: ids.child, preferred_term: "Child target" }] };
      } else if (pathname.startsWith("/api/size/")) {
        body = { sqlite_human: "1 KB", ndjson_human: "1 KB" };
      } else {
        unexpected.push(request.url());
        return route.abort();
      }
      return route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(body) });
    });

    const browserPage = await context.newPage();
    browserPage.on("pageerror", error => pageErrors.push(error.message));
    const clickRequest = async (button, expected) => {
      // A missing bindConceptButtons call must fail, not merely leave a safe DOM.
      await Promise.all([
        browserPage.waitForRequest(request => request.url() === expected, { timeout: 3000 }),
        button.click({ timeout: 3000 }),
      ]);
    };
    const assertSafe = async () => {
      assert(await browserPage.evaluate(() => window.__guiBoundaryExecuted === false), "Injected JavaScript executed");
      assert(await browserPage.locator("#concept-detail img, #concept-detail svg, #concept-detail script").count() === 0,
        "Display data created an HTML element");
      assert(unexpected.length === 0, `Unexpected request(s): ${JSON.stringify(unexpected)}`);
      assert(pageErrors.length === 0, `Browser error(s): ${JSON.stringify(pageErrors)}`);
    };

    for (const malicious of [false, true]) {
      for (const site of ["parent", "attribute", "show-children", "child", "owl"]) {
        const scenario = `${malicious ? "malicious" : "numeric"}/${site}`;
        ids = Object.fromEntries(Object.entries({
          focal: "22298006", parent: "404684003", attribute: "74281007", child: "46635009", owl: "363698007",
        }).map(([key, value]) => [key, malicious ? value + payload : value]));
        requests = [];
        unexpected = [];
        pageErrors = [];
        try {
          await browserPage.goto(origin, { waitUntil: "networkidle" });
          await browserPage.locator("#search-input").fill("Focal result");
          await clickRequest(browserPage.locator("#results-list .result-item"), apiUrl("concept", ids.focal));
          await browserPage.getByRole("heading", { name: "Focal concept", exact: true }).waitFor();
          await assertSafe();

          if (site === "parent" || site === "attribute") {
            const label = site === "parent" ? "Parent target" : "Attribute target";
            await clickRequest(browserPage.getByRole("button", { name: label, exact: true }), apiUrl("concept", ids[site]));
          } else if (site === "owl") {
            const owl = browserPage.locator("#stated-owl");
            const summary = owl.locator(":scope > details > summary");
            assert((await summary.innerText()).includes("2 active, 1 unparsed"), "Missing member counts");
            await summary.press("Enter");
            const tree = owl.locator(".owl-tree");
            const text = await tree.innerText();
            const left = text.indexOf("ObjectIntersectionOf");
            assert(left >= 0 && left < text.indexOf(`:${ids.focal}`), "Lost or reversed the subclass axiom");
            assert(text.includes(literal), "Changed the OWL literal");
            assert(text.includes(":55641003") && !text.includes("unsafe"), "Unsafe annotation was displayed");
            const source = owl.locator(".owl-source");
            assert(await source.last().isVisible(), "Unparsed expression was hidden");
            assert(await source.last().textContent() === `Unknown(\n${display})`, "Changed the original expression");
            await owl.locator(".owl-original summary").first().press("Enter");
            assert(await source.first().innerText() === display, "Lost parsed member source");
            const button = tree.locator("button");
            assert(await button.innerText() === `|${display}|`, "Changed OWL term text");
            assert(await button.getAttribute("data-concept-id") === ids.owl, "Changed OWL navigation ID");
            await assertSafe();
            await clickRequest(button, apiUrl("concept", ids.owl));
          } else {
            await clickRequest(browserPage.getByRole("button", { name: "Show children", exact: true }), apiUrl("children", ids.focal));
            const child = browserPage.locator("#children-container [data-concept-id]");
            await child.waitFor();
            assert(await child.getAttribute("data-concept-id") === ids.child, "Child ID changed during HTML parsing");
            if (site === "child") await clickRequest(child, apiUrl("concept", ids.child));
          }
          if (site !== "show-children") {
            await browserPage.getByRole("heading", { name: "Reached target", exact: true }).waitFor();
            const expected = site === "parent" ? "--refsets all"
              : site === "attribute" ? "Could not read OWL data" : "No active axioms";
            assert((await browserPage.locator("#stated-owl").innerText()).includes(expected), `Expected ${expected}`);
            assert(await browserPage.locator(".owl-tree").count() === 0, "Previous concept's axiom remained visible");
          }
          await browserPage.waitForLoadState("networkidle");
          await assertSafe();
          const actual = requests.filter(url => url.startsWith(`${origin}/api/concept/`) || url.startsWith(`${origin}/api/children/`));
          const expected = [apiUrl("concept", ids.focal)];
          if (site === "show-children" || site === "child") expected.push(apiUrl("children", ids.focal));
          if (site !== "show-children") expected.push(apiUrl("concept", ids[site]));
          assert(JSON.stringify(actual) === JSON.stringify(expected),
            `IDs did not round-trip through request URLs: ${JSON.stringify({ actual, expected })}`);
          passed.push(scenario);
        } catch (error) {
          throw new Error(`${scenario}: ${error.message}`);
        }
      }
    }

    // Complete a prior request last. It must not replace the new selection.
    const slowUrl = apiUrl("concept", ids.focal);
    let release;
    delayFocal = new Promise(resolve => { release = resolve; });
    const requested = browserPage.waitForRequest(request => request.url() === slowUrl, { timeout: 3000 });
    const slow = browserPage.evaluate(id => loadConcept(id), ids.focal);
    try {
      await requested;
      await browserPage.evaluate(id => loadConcept(id), ids.owl);
    } finally {
      release();
      await slow;
    }
    assert(await browserPage.locator("#concept-detail h1").innerText() === "Reached target", "Late response changed the concept");
    assert(await browserPage.locator(".owl-tree").count() === 0, "Late response replaced the OWL definition");
    await assertSafe();
    passed.push("owl/late-response");

    return { passed, scenarios: passed.length, injectedJavaScriptExecuted: false };
  } finally {
    await context.close();
  }
}
