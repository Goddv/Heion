// Find in page. Evaluated as `(FIND)(query, wanted, colors, options)` in the
// active page.
//
// Searches the visible text of the document and of its same-origin frames,
// treating any run of whitespace as one space. Case is ignored unless
// `options.matchCase`, and with `options.wholeWords` a match has to start and
// end at the edges of words. Every match is
// highlighted, the one numbered `wanted` (or, when `wanted` is negative, the
// first one at or below the top of the viewport) in `colors.current` and the
// rest in `colors.other`, each an RGBA array from 0 to 1, and that one is
// scrolled into view. When `colors` is null the bar is closing: the highlights
// go and match `wanted` becomes the selection, as in other browsers.
//
// The highlights travel to the engine as the result's hidden `textHighlights`
// ranges, one per text node, and `textHighlightColors`, four numbers for each.
// Heion's Servo paints them; nothing is added to the page's DOM.
//
// Returns { total, index, capped }. An empty query clears the highlights.
(query, wanted, colors, options) => {
  const matchCase = Boolean(options && options.matchCase);
  const wholeWords = Boolean(options && options.wholeWords);
  const fold = (text) => matchCase ? text : text.toLowerCase();
  const WORD = /[\p{L}\p{N}\p{M}_]/u;
  const LIMIT = 1000;
  const SKIP = new Set([
    "SCRIPT", "STYLE", "NOSCRIPT", "TEMPLATE", "TEXTAREA", "SELECT", "OPTION",
    "HEAD", "TITLE",
  ]);

  const documents = [];
  const collect = (doc) => {
    documents.push(doc);
    for (const frame of doc.querySelectorAll("iframe, frame")) {
      try {
        const inner = frame.contentDocument;
        if (inner && inner.documentElement) collect(inner);
      } catch (error) {
        // A cross-origin frame cannot be read from here.
      }
    }
  };
  collect(document);

  const clear = () => {
    for (const doc of documents) {
      const selection = doc.defaultView && doc.defaultView.getSelection();
      if (selection) selection.removeAllRanges();
    }
  };

  // The result, with the highlights for the engine kept out of what is sent
  // back to Heion.
  const answer = (total, index, capped, ranges, tints) => {
    const result = { total, index, capped };
    Object.defineProperty(result, "textHighlights", { value: ranges });
    Object.defineProperty(result, "textHighlightColors", { value: tints });
    return result;
  };

  const needle = fold(query.replace(/\s+/g, " "));
  if (!needle.trim()) {
    if (colors) clear();
    return answer(0, 0, false, [], []);
  }

  // The text, normalised, with where each of its characters came from.
  let haystack = "";
  const nodes = [];
  const owner = [];
  const offset = [];
  const shown = new Map();
  const blocks = new Map();

  const visible = (element) => {
    let known = shown.get(element);
    if (known === undefined) {
      known = false;
      for (let node = element; node; node = node.parentElement) {
        if (SKIP.has(node.tagName)) break;
        if (node === element.ownerDocument.documentElement) {
          known = true;
          break;
        }
      }
      if (known) {
        const style = element.ownerDocument.defaultView.getComputedStyle(element);
        known = style.visibility !== "hidden" && style.visibility !== "collapse" &&
          element.getClientRects().length > 0;
      }
      shown.set(element, known);
    }
    return known;
  };

  const blockOf = (element) => {
    let block = blocks.get(element);
    if (block === undefined) {
      block = element;
      const view = element.ownerDocument.defaultView;
      while (block.parentElement) {
        const display = view.getComputedStyle(block).display;
        if (!display.startsWith("inline") && display !== "contents") break;
        block = block.parentElement;
      }
      blocks.set(element, block);
    }
    return block;
  };

  // Frames are read where they sit in their parent, so matches are numbered
  // in reading order.
  let block = null;
  let space = true;
  let pieces = [];
  const walk = (doc) => {
    const walker = doc.createTreeWalker(
      doc.documentElement,
      NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
    );
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (node.nodeType === Node.ELEMENT_NODE) {
        if (node.tagName !== "IFRAME" && node.tagName !== "FRAME") continue;
        let inner = null;
        try {
          inner = node.contentDocument;
        } catch (error) {
          // A cross-origin frame cannot be read from here.
        }
        if (inner && inner.documentElement && visible(node)) {
          block = null;
          walk(inner);
          block = null;
        }
        continue;
      }
      const parent = node.parentElement;
      const data = node.data;
      if (!parent || !data || !visible(parent)) continue;
      const here = blockOf(parent);
      if (here !== block) {
        // A line break never matches the needle, whose whitespace is all
        // spaces, so a match cannot run from one paragraph into the next.
        pieces.push("\n");
        owner.push(-1);
        offset.push(0);
        block = here;
        space = true;
      }
      const index = nodes.length;
      nodes.push(node);
      for (let at = 0; at < data.length; at++) {
        const character = data[at];
        if (/\s/.test(character)) {
          if (space) continue;
          space = true;
          pieces.push(" ");
          owner.push(index);
          offset.push(at);
          continue;
        }
        space = false;
        const lower = fold(character);
        for (let unit = 0; unit < lower.length; unit++) {
          pieces.push(lower[unit]);
          owner.push(index);
          offset.push(at);
        }
      }
    }
  };
  walk(document);
  haystack = pieces.join("");
  pieces = [];

  // A word edge: the text on one side is a word character and on the other
  // is not, or the text ends.
  const edge = (before, after) =>
    !(before && WORD.test(before) && after && WORD.test(after));
  const bounded = (from) =>
    edge(haystack[from - 1], needle[0]) &&
    edge(needle[needle.length - 1], haystack[from + needle.length]);

  const starts = [];
  for (let from = haystack.indexOf(needle); from !== -1;) {
    if (wholeWords && !bounded(from)) {
      from = haystack.indexOf(needle, from + 1);
      continue;
    }
    starts.push(from);
    if (starts.length > LIMIT) break;
    from = haystack.indexOf(needle, from + needle.length);
  }
  const capped = starts.length > LIMIT;
  if (capped) starts.length = LIMIT;
  if (!starts.length) {
    if (colors) clear();
    return answer(0, 0, false, [], []);
  }

  // A match as ranges within single text nodes, which is what the engine paints.
  const piecesAt = (start) => {
    const ranges = [];
    let node = -1;
    let from = 0;
    let to = 0;
    const flush = () => {
      if (node < 0) return;
      const range = nodes[node].ownerDocument.createRange();
      range.setStart(nodes[node], from);
      range.setEnd(nodes[node], to);
      ranges.push(range);
    };
    for (let at = start; at < start + needle.length; at++) {
      if (owner[at] !== node) {
        flush();
        node = owner[at];
        from = offset[at];
      }
      to = offset[at] + 1;
    }
    flush();
    return ranges;
  };

  const rangeAt = (start) => {
    const last = start + needle.length - 1;
    const first = nodes[owner[start]];
    const range = first.ownerDocument.createRange();
    range.setStart(first, offset[start]);
    range.setEnd(nodes[owner[last]], offset[last] + 1);
    return range;
  };

  // Where a match is. The engine can place a range's box far from its text,
  // so the box is only trusted when it lies within its element's.
  const where = (range) => {
    const element = range.startContainer.parentElement;
    const outer = element.getBoundingClientRect();
    const inner = range.getBoundingClientRect();
    const inside = inner.width > 0 && inner.height > 0 &&
      inner.top >= outer.top - 1 && inner.bottom <= outer.bottom + 1 &&
      inner.left >= outer.left - 1 && inner.right <= outer.right + 1;
    return inside ? inner : outer;
  };

  let index = wanted;
  if (index < 0) {
    // Start from what the reader is looking at, like other browsers do.
    index = 0;
    for (let candidate = 0; candidate < starts.length; candidate++) {
      const range = rangeAt(starts[candidate]);
      if (range.startContainer.ownerDocument !== document) continue;
      if (where(range).bottom >= 0) {
        index = candidate;
        break;
      }
    }
  }
  index = ((index % starts.length) + starts.length) % starts.length;

  const range = rangeAt(starts[index]);
  const doc = range.startContainer.ownerDocument;
  clear();
  if (!colors) {
    doc.defaultView.getSelection().addRange(range);
    return answer(starts.length, index, capped, [], []);
  }

  const ranges = [];
  const tints = [];
  starts.forEach((start, number) => {
    const tint = number === index ? colors.current : colors.other;
    for (const piece of piecesAt(start)) {
      ranges.push(piece);
      tints.push(...tint);
    }
  });

  // Scrolled by hand, from one measurement taken before anything moves:
  // scrollIntoView, and reading positions back after a scroll, both proved
  // unreliable when driven from here. Each scrolling box around the target
  // centres it; the window then scrolls by what is left.
  const reveal = (view, rect, element) => {
    const scrolls = (style, axis) => /(auto|scroll|overlay)/.test(style[axis]);
    let shiftX = 0;
    let shiftY = 0;
    const root = view.document.documentElement;
    for (let box = element; box && box !== root && box !== view.document.body;
         box = box.parentElement) {
      const style = view.getComputedStyle(box);
      const vertical = scrolls(style, "overflowY") && box.scrollHeight > box.clientHeight;
      const horizontal = scrolls(style, "overflowX") && box.scrollWidth > box.clientWidth;
      if (!vertical && !horizontal) continue;
      const outer = box.getBoundingClientRect();
      const top = rect.top - shiftY;
      const left = rect.left - shiftX;
      if (vertical && (top < outer.top || top + rect.height > outer.top + box.clientHeight)) {
        const before = box.scrollTop;
        box.scrollTop = before + top - outer.top - (box.clientHeight - rect.height) / 2;
        shiftY += box.scrollTop - before;
      }
      if (horizontal && (left < outer.left || left + rect.width > outer.left + box.clientWidth)) {
        const before = box.scrollLeft;
        box.scrollLeft = before + left - outer.left - (box.clientWidth - rect.width) / 2;
        shiftX += box.scrollLeft - before;
      }
    }
    const top = rect.top - shiftY;
    const left = rect.left - shiftX;
    let x = view.scrollX;
    let y = view.scrollY;
    if (top < 0 || top + rect.height > view.innerHeight) {
      y += top - (view.innerHeight - rect.height) / 2;
    }
    if (left < 0 || left + rect.width > view.innerWidth) {
      x += left - (view.innerWidth - rect.width) / 2;
    }
    if (x !== view.scrollX || y !== view.scrollY) view.scrollTo(x, y);
  };

  // From a task of the page's own: a scroll made while the browser evaluates
  // this script reaches the document but not the screen until something else
  // updates the rendering.
  doc.defaultView.setTimeout(() => {
    reveal(doc.defaultView, where(range), range.startContainer.parentElement);
    for (let view = doc.defaultView; view.frameElement; view = view.parent) {
      reveal(view.parent, view.frameElement.getBoundingClientRect(), view.frameElement);
    }
  }, 0);

  return answer(starts.length, index, capped, ranges, tints);
}
