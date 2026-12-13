//! Quiet Mode: the article on the page, alone, in Heion's own type and
//! colours.
//!
//! A fixed script finds the page's main text by where its paragraphs
//! gather, copies it with only the elements and attributes an article
//! needs, and puts it in place of the page. Nothing of the page's own
//! script, style or chrome survives into the copy. Reloading the page
//! leaves Quiet Mode, as it does in Safari's Reader.
//!
//! The script is the same for every page: only Heion's colours, which are
//! numbers, are written into it. Nothing a page supplies is.

use heion_core::theme::Palette;

/// What the page answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It is in Quiet Mode now.
    Quiet,
    /// It found no article worth showing alone.
    NoArticle,
}

impl Outcome {
    pub fn from_result(result: &Result<servo::JSValue, servo::JavaScriptEvaluationError>) -> Self {
        match result {
            Ok(servo::JSValue::Boolean(true)) => Self::Quiet,
            _ => Self::NoArticle,
        }
    }
}

fn css_colour(colour: egui::Color32) -> String {
    format!(
        "rgba({}, {}, {}, {:.3})",
        colour.r(),
        colour.g(),
        colour.b(),
        f32::from(colour.a()) / 255.0
    )
}

/// The script that puts the active page into Quiet Mode, styled from
/// `palette`. Evaluates to `true` when it did.
pub fn script(palette: &Palette) -> String {
    // The page's own background, not the chrome's tint: an opaque colour,
    // so the reader reads the same over any material.
    let background = egui::Color32::from_rgb(palette.bg.r(), palette.bg.g(), palette.bg.b());
    let style = STYLE
        .replace("{background}", &css_colour(background))
        .replace("{text}", &css_colour(palette.text))
        .replace("{muted}", &css_colour(palette.text_muted))
        .replace("{accent}", &css_colour(palette.accent))
        .replace("{surface}", &css_colour(palette.surface))
        .replace("{scheme}", if palette.dark { "dark" } else { "light" });
    // `serde_json` writes the style as a JavaScript string literal, quotes
    // and all.
    let style = serde_json::to_string(&style).unwrap_or_else(|_| "\"\"".to_owned());
    SCRIPT.replace("__HEION_STYLE__", &style)
}

const STYLE: &str = r#"
:root { color-scheme: {scheme}; }
html { background: {background}; }
body {
  margin: 0; padding: 56px 24px 96px; background: {background}; color: {text};
  font: 20px/1.6 "Iowan Old Style", "Charter", "Georgia", serif;
  -webkit-font-smoothing: antialiased; text-rendering: optimizeLegibility;
}
main { max-width: 680px; margin: 0 auto; }
header { margin-bottom: 40px; }
.heion-site { font: 600 13px/1.4 system-ui, sans-serif; letter-spacing: .06em;
  text-transform: uppercase; color: {accent}; }
h1.heion-title { font: 700 38px/1.2 system-ui, sans-serif; margin: 10px 0 12px;
  letter-spacing: -.01em; }
.heion-byline { font: 15px/1.4 system-ui, sans-serif; color: {muted}; }
h1, h2, h3, h4, h5, h6 { font-family: system-ui, sans-serif; line-height: 1.25;
  margin: 1.6em 0 .5em; }
h2 { font-size: 27px; } h3 { font-size: 23px; } h4, h5, h6 { font-size: 20px; }
p, ul, ol, blockquote, pre, figure, table { margin: 0 0 1.1em; }
a { color: {accent}; text-decoration-thickness: 1px; text-underline-offset: 3px; }
img, video { max-width: 100%; height: auto; border-radius: 10px; display: block;
  margin: 0 auto; }
figure { margin-left: 0; margin-right: 0; }
figcaption { font: 14px/1.45 system-ui, sans-serif; color: {muted}; margin-top: 8px;
  text-align: center; }
blockquote { border-left: 3px solid {accent}; margin-left: 0; padding-left: 20px;
  color: {muted}; font-style: italic; }
pre, code { font: 15px/1.5 ui-monospace, "SF Mono", Menlo, monospace; }
pre { background: {surface}; padding: 14px 16px; border-radius: 10px; overflow-x: auto; }
:not(pre) > code { background: {surface}; padding: 1px 5px; border-radius: 5px; }
table { border-collapse: collapse; width: 100%; font-size: 16px; }
td, th { border-bottom: 1px solid {surface}; padding: 6px 8px; text-align: left; }
hr { border: 0; border-top: 1px solid {surface}; margin: 2em 0; }
"#;

const SCRIPT: &str = r#"(() => {
  const root = document.documentElement;
  if (root.dataset.heionQuiet) return true;
  const body = document.body;
  if (!body) return false;

  const textOf = (node) => (node.innerText || node.textContent || "").trim();
  const linkText = (node) => {
    let total = 0;
    for (const link of node.querySelectorAll("a")) total += textOf(link).length;
    return total;
  };

  // Where the paragraphs gather. Each paragraph long enough to be prose
  // gives its length to its parent and half to the grandparent, as
  // Readability does; text that is mostly links counts for little.
  const scores = new Map();
  for (const paragraph of body.querySelectorAll("p, pre, blockquote, li")) {
    const length = textOf(paragraph).length;
    if (length < 60) continue;
    const links = linkText(paragraph) / Math.max(length, 1);
    const worth = length * (1 - Math.min(links, 0.9));
    const parent = paragraph.parentElement;
    if (!parent) continue;
    scores.set(parent, (scores.get(parent) || 0) + worth);
    const grandparent = parent.parentElement;
    if (grandparent) scores.set(grandparent, (scores.get(grandparent) || 0) + worth / 2);
  }
  let best = null, bestScore = 0;
  for (const [node, score] of scores) {
    const hint = /article|content|entry|post|story|body|main|text/i.test(
      (node.id || "") + " " + (node.className || "")) ? 1.2 : 1;
    const weighted = score * hint;
    if (weighted > bestScore) { best = node; bestScore = weighted; }
  }
  if (!best) return false;
  // An article in sections, as Wikipedia's, scores section by section:
  // climb while a sibling holds prose too.
  const own = (node) => scores.get(node) || 0;
  for (let parent = best.parentElement; parent && parent !== body; parent = best.parentElement) {
    const floor = Math.max(own(best) * 0.2, 200);
    const siblings = [...parent.children].filter((child) => child !== best && own(child) >= floor);
    if (siblings.length === 0) break;
    best = parent;
    bestScore = Math.max(bestScore, own(parent));
  }
  // An <article> around it, not much bigger, is the author's own frame.
  const frame = best.closest("article");
  if (frame && frame !== best && textOf(frame).length < 2 * textOf(best).length) best = frame;
  if (bestScore < 500) return false;

  // Copy only what an article is made of.
  const keep = new Set(["P", "H1", "H2", "H3", "H4", "H5", "H6", "UL", "OL", "LI",
    "BLOCKQUOTE", "PRE", "CODE", "EM", "I", "STRONG", "B", "A", "IMG", "FIGURE",
    "FIGCAPTION", "PICTURE", "TABLE", "THEAD", "TBODY", "TR", "TD", "TH", "BR",
    "HR", "SUP", "SUB", "SMALL", "MARK", "DL", "DT", "DD", "SPAN", "DIV",
    "SECTION", "ARTICLE", "TIME", "ABBR", "Q", "CITE", "S", "U", "KBD"]);
  const drop = /^(SCRIPT|STYLE|NOSCRIPT|IFRAME|FORM|BUTTON|INPUT|SELECT|TEXTAREA|NAV|ASIDE|FOOTER|SVG|CANVAS|OBJECT|EMBED|DIALOG|TEMPLATE|LINK|META)$/;
  const noise = /comment|share|social|related|promo|advert|sponsor|newsletter|subscribe|footer|sidebar|popup|modal|cookie|banner|breadcrumb|tags|author-bio|noprint|metadata|navbox|ambox|infobox|hatnote|editsection|shortdescription/i;
  const absolute = (value) => { try { return new URL(value, document.baseURI).href; } catch (e) { return null; } };
  const copy = (node) => {
    if (node.nodeType === Node.TEXT_NODE) return document.createTextNode(node.textContent);
    if (node.nodeType !== Node.ELEMENT_NODE) return null;
    const tag = node.tagName;
    if (drop.test(tag)) return null;
    if (node.getAttribute("aria-hidden") === "true" || node.hidden) return null;
    const label = (node.id || "") + " " + (typeof node.className === "string" ? node.className : "");
    if (node !== best && noise.test(label) && textOf(node).length < 2000) return null;
    if (tag !== "IMG" && node !== best && /^(DIV|SECTION|UL|OL)$/.test(tag)) {
      const length = textOf(node).length;
      if (length > 0 && linkText(node) / length > 0.6) return null;
    }
    if (!keep.has(tag)) {
      const fragment = document.createDocumentFragment();
      for (const child of node.childNodes) { const kept = copy(child); if (kept) fragment.appendChild(kept); }
      return fragment;
    }
    const out = document.createElement(tag === "SPAN" || tag === "DIV" || tag === "SECTION"
      || tag === "ARTICLE" ? (tag === "SPAN" ? "span" : "div") : tag.toLowerCase());
    if (tag === "A") {
      const href = absolute(node.getAttribute("href") || "");
      if (href && /^https?:|^mailto:/.test(href)) out.setAttribute("href", href);
    }
    if (tag === "IMG") {
      const source = node.currentSrc || node.getAttribute("src") || node.getAttribute("data-src")
        || node.getAttribute("data-lazy-src") || "";
      const src = absolute(source);
      if (!src || !/^https?:|^data:image\//.test(src)) return null;
      // An icon, not a picture.
      const width = Number(node.getAttribute("width")) || node.naturalWidth || 0;
      if (width > 0 && width < 64) return null;
      out.setAttribute("src", src);
      out.setAttribute("alt", node.getAttribute("alt") || "");
      return out;
    }
    if (tag === "PICTURE") {
      const image = node.querySelector("img");
      return image ? copy(image) : null;
    }
    for (const name of ["title", "datetime", "colspan", "rowspan"]) {
      if (node.hasAttribute(name)) out.setAttribute(name, node.getAttribute(name));
    }
    for (const child of node.childNodes) { const kept = copy(child); if (kept) out.appendChild(kept); }
    return out;
  };
  const article = copy(best);
  if (!article) return false;

  const meta = (selector) => {
    const element = document.querySelector(selector);
    return element ? (element.getAttribute("content") || "").trim() : "";
  };
  // The page's own heading, unless it is the site's name: og:title and
  // <title> tend to carry the site after a dash.
  const heading = body.querySelector("h1");
  const named = heading ? textOf(heading) : "";
  const social = meta('meta[property="og:title"]');
  const title = (named && (!social || social.includes(named)) ? named : social)
    || named || document.title || "";
  const byline = meta('meta[name="author"]') || meta('meta[property="article:author"]');
  const site = meta('meta[property="og:site_name"]') || location.hostname.replace(/^www\./, "");

  // The article's own first heading would repeat the title.
  const first = article.querySelector ? article.querySelector("h1") : null;
  if (first && textOf(first) === title) first.remove();

  const head = document.createElement("head");
  const charset = document.createElement("meta");
  charset.setAttribute("charset", "utf-8");
  const viewport = document.createElement("meta");
  viewport.setAttribute("name", "viewport");
  viewport.setAttribute("content", "width=device-width, initial-scale=1");
  const titleElement = document.createElement("title");
  titleElement.textContent = document.title;
  const style = document.createElement("style");
  style.textContent = __HEION_STYLE__;
  head.append(charset, viewport, titleElement, style);

  const page = document.createElement("body");
  const main = document.createElement("main");
  const header = document.createElement("header");
  const siteLine = document.createElement("div");
  siteLine.className = "heion-site";
  siteLine.textContent = site;
  const titleLine = document.createElement("h1");
  titleLine.className = "heion-title";
  titleLine.textContent = title;
  header.append(siteLine, titleLine);
  if (byline) {
    const bylineLine = document.createElement("div");
    bylineLine.className = "heion-byline";
    bylineLine.textContent = byline;
    header.append(bylineLine);
  }
  main.append(header, article);
  page.append(main);

  // Out goes the page, its styles and its scripts' nodes with it.
  while (root.firstChild) root.removeChild(root.firstChild);
  for (const attribute of [...root.attributes]) root.removeAttribute(attribute.name);
  root.append(head, page);
  root.dataset.heionQuiet = "1";
  window.scrollTo(0, 0);
  return true;
})()"#;

impl crate::RunningApp {
    /// Put the active page into Quiet Mode, or take it out by loading it
    /// again.
    pub(crate) fn toggle_quiet(&mut self) {
        let Some(webview) = self.state.active_tab_webview() else {
            return;
        };
        let id = webview.id();
        if self.state.quiet.borrow().contains(&id) {
            self.state.quiet.borrow_mut().remove(&id);
            webview.reload();
            self.state.window.request_redraw();
            return;
        }
        let proxy = self.animation_waker.0.clone();
        webview.evaluate_javascript(script(&self.palette()), move |result| {
            let _ = proxy.send_event(crate::WakerEvent::QuietAnswered {
                webview: id,
                outcome: Outcome::from_result(&result),
            });
        });
    }

    pub(crate) fn resolve_quiet(&mut self, webview: servo::WebViewId, outcome: Outcome) {
        match outcome {
            Outcome::Quiet => {
                self.state.quiet.borrow_mut().insert(webview);
            },
            Outcome::NoArticle => {
                self.state.toasts.borrow_mut().raise(
                    crate::l10n::text("quiet-no-article").to_owned(),
                    String::new(),
                    "heion-quiet".to_owned(),
                    false,
                    std::time::Instant::now(),
                );
            },
        }
        self.state.window.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_style_goes_in_as_one_string_literal() {
        use heion_core::theme::{AccentColor, Appearance, ThemeMode, resolve};
        let palette = resolve(
            ThemeMode::Dark,
            true,
            AccentColor::Lavender,
            &Appearance::classic(),
        );
        let script = script(&palette);
        assert!(!script.contains("__HEION_STYLE__"));
        assert!(!script.contains("{background}"));
        assert!(script.contains("style.textContent = \""));
    }
}
